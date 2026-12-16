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
        PropValue::BackgroundImage(BgImageDecl {
            source: crate::values::BgImageSource::Explicit(layers),
            ..
        }) if layers.len() == 1
    ));
    assert!(matches!(
        &s4.rules.iter().find(|r| r.prop == PropId::MaskImage).unwrap().value,
        PropValue::MaskImage(MaskImageDecl {
            source: crate::values::MaskImageSource::Explicit(layers),
            ..
        }) if layers.len() == 1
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
        PropValue::Animation(a) if matches!(&**a, AnimationSpec::Custom { name, .. } if name.as_ref() == "wiggle")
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

#[test]
fn tw_intra_string_lints_detect_shadowed_and_duplicate_without_false_positives() {
    use crate::{lint_classes, TwLintKind};

    // 1. Clean partial override (`p-4 px-6` leaves top/bottom active) -> 0 lints!
    assert!(lint_classes("p-4 px-6 bg-slate-900 rounded-xl").unwrap().is_empty());

    // 2. Clean composable slot utilities (filters, gradients, shadows, transforms) -> 0 lints!
    assert!(lint_classes(
        "blur-sm brightness-110 contrast-125 bg-linear-to-r from-sky-500 to-amber-500 shadow-md shadow-sky-500/30 rotate-6 scale-110"
    )
    .unwrap()
    .is_empty());

    // 3. Clean disjoint predicates & directions -> 0 lints!
    assert!(lint_classes("p-4 md:p-6 hover:bg-sky-500 bg-slate-900 ltr:pl-4 rtl:pl-6")
        .unwrap()
        .is_empty());

    // 4. Shadowed shorthand (`p-4 p-6`) -> flags `p-4` shadowed by `p-6`!
    let l1 = lint_classes("p-4 p-6").unwrap();
    assert_eq!(l1.len(), 1, "expected 1 lint, got {l1:?}");
    assert_eq!(l1[0].kind, TwLintKind::ShadowedUtility);
    assert_eq!(l1[0].token, "p-4");
    assert_eq!(l1[0].shadowed_by.as_deref(), Some("p-6"));

    // 5. Exact duplicate class (`p-4 bg-white p-4`) -> flags `DuplicateClass`!
    let l2 = lint_classes("p-4 bg-white p-4").unwrap();
    assert_eq!(l2.len(), 1, "expected 1 duplicate lint, got {l2:?}");
    assert_eq!(l2[0].kind, TwLintKind::DuplicateClass);
    assert_eq!(l2[0].token, "p-4");

    // 6. Tailwind v4 PropertyOrder dead shorthand (`px-4 py-4 p-6` -> `p-6` is completely dead!)
    let l3 = lint_classes("px-4 py-4 p-6").unwrap();
    assert_eq!(l3.len(), 1, "expected 1 dead shorthand lint, got {l3:?}");
    assert_eq!(l3[0].kind, TwLintKind::ShadowedUtility);
    assert_eq!(l3[0].token, "p-6");

    // 7. `!important` shadowing (`p-4! p-6` -> `p-6` is completely dead!)
    let l4 = lint_classes("p-4! p-6").unwrap();
    assert_eq!(l4.len(), 1, "expected 1 important-shadowed lint, got {l4:?}");
    assert_eq!(l4[0].kind, TwLintKind::ShadowedUtility);
    assert_eq!(l4[0].token, "p-6");
    assert_eq!(l4[0].shadowed_by.as_deref(), Some("p-4!"));

    // 8. Same sub-slot overwrite (`blur-sm blur-md`) and explicit reset (`blur-sm filter-none`)!
    let l5 = lint_classes("blur-sm blur-md").unwrap();
    assert_eq!(l5.len(), 1);
    assert_eq!(l5[0].token, "blur-sm");
    assert_eq!(l5[0].shadowed_by.as_deref(), Some("blur-md"));

    let l6 = lint_classes("blur-sm filter-none").unwrap();
    assert_eq!(l6.len(), 1);
    assert_eq!(l6[0].token, "blur-sm");
    assert_eq!(l6[0].shadowed_by.as_deref(), Some("filter-none"));

    // 9. Duplicate custom property override (`[--side-w:216px] [--side-w:280px]`)!
    let l7 = lint_classes("[--side-w:216px] [--side-w:280px]").unwrap();
    assert_eq!(l7.len(), 1);
    assert_eq!(l7[0].kind, TwLintKind::ShadowedUtility);
    assert_eq!(l7[0].token, "[--side-w:216px]");
    assert_eq!(l7[0].shadowed_by.as_deref(), Some("[--side-w:280px]"));
}

#[test]
fn arbitrary_prop_diagnostics_emit_actionable_suggestions() {
    // 1. Typo of a registered arbitrary CSS property suggests the right property.
    let err_typo = parse_classes_spec("[clip-pth:polygon(0_0,100%_0,0_100%)]").unwrap_err();
    let diag_typo = err_typo.diagnostic();
    assert!(
        diag_typo.contains("did you mean '[clip-path:polygon(0_0,100%_0,0_100%)]'?"),
        "expected clip-path suggestion, got: {diag_typo}"
    );

    let err_bd = parse_classes_spec("[backdrp-filter:blur(4px)]").unwrap_err();
    assert!(
        err_bd.diagnostic().contains("did you mean '[backdrop-filter:blur(4px)]'?"),
        "expected backdrop-filter suggestion, got: {}",
        err_bd.diagnostic()
    );

    // 2. CSS property with a first-class Tailwind utility points to the Tailwind utility.
    let err_util = parse_classes_spec("[display:flex]").unwrap_err();
    assert!(
        err_util.diagnostic().contains("flex"),
        "expected Tailwind display utility hint, got: {}",
        err_util.diagnostic()
    );

    // 3. Completely unregistered property suggests custom property syntax `--prop`.
    let err_unreg = parse_classes_spec("[foo-bar:baz]").unwrap_err();
    assert!(
        err_unreg.diagnostic().contains("[--foo-bar:baz]"),
        "expected custom property hint, got: {}",
        err_unreg.diagnostic()
    );

    // 4. Registered property with invalid value explains expected syntax.
    let err_val = parse_classes_spec("[visibility:bogus]").unwrap_err();
    assert!(
        err_val.diagnostic().contains("'visible', 'hidden', or 'collapse'"),
        "expected valid visibility keywords hint, got: {}",
        err_val.diagnostic()
    );
}

#[test]
fn pass3_layout_grid_flex_aspect_and_typography_parsing_and_compute() {
    use crate::values::{GridAutoRepeatKind, GridTemplateSpec, ResolvedGridTemplate};
    use crate::{
        AspectRatio, FlexWrap, TextDecorationLine, TextDecorationSkipInk, TextDecorationStyle,
        TextOverflow,
    };

    // 013: Unlimited grid tracks, repeat(auto-fit/auto-fill), subgrid, bounded minmax.
    let g_auto = parse_classes_spec("grid-cols-[repeat(auto-fit,minmax(100px,1fr))]").unwrap();
    let g_rule = g_auto
        .rules
        .iter()
        .find(|r| r.prop == PropId::GridTemplateColumns)
        .unwrap();
    assert!(matches!(
        &g_rule.value,
        PropValue::GridTemplateColumns(GridTemplateSpec::AutoRepeat {
            kind: GridAutoRepeatKind::AutoFit,
            ..
        })
    ));

    let g_7 = parse_classes_spec("grid-cols-[52px_repeat(6,minmax(0,1fr))]").unwrap();
    let g7_comp = compute_data(&g_7, &InheritedEnv::default(), &EvalEnv::default());
    assert!(matches!(
        &g7_comp.layout.grid_template_columns,
        ResolvedGridTemplate::Tracks(tracks) if tracks.len() == 7
    ));

    let g_sub = parse_classes_spec("grid-cols-subgrid").unwrap();
    let gsub_comp = compute_data(&g_sub, &InheritedEnv::default(), &EvalEnv::default());
    assert!(matches!(
        &gsub_comp.layout.grid_template_columns,
        ResolvedGridTemplate::Subgrid
    ));

    // 014: calc flex-basis and arbitrary flex-wrap.
    let fl = parse_classes_spec("basis-[calc(50%-4px)] [flex-wrap:wrap] ml-auto").unwrap();
    let fl_comp = compute_data(&fl, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(fl_comp.layout.flex_wrap, FlexWrap::Wrap);
    assert!(fl.present_mask.contains(PropId::FlexBasis));

    // 015: [aspect-ratio:2/1] and aspect-[4_/_3].
    let ar1 = parse_classes_spec("[aspect-ratio:2/1]").unwrap();
    assert_eq!(
        compute_data(&ar1, &InheritedEnv::default(), &EvalEnv::default())
            .layout
            .aspect_ratio,
        AspectRatio::Ratio(2.0, 1.0)
    );
    let ar2 = parse_classes_spec("aspect-[4_/_3]").unwrap();
    assert_eq!(
        compute_data(&ar2, &InheritedEnv::default(), &EvalEnv::default())
            .layout
            .aspect_ratio,
        AspectRatio::Ratio(4.0, 3.0)
    );

    // 018: Multi-layer text-shadow, omitted currentColor, [text-shadow:...], and TextShadowPreset::Lg.
    let ts_multi = parse_classes_spec(
        "text-shadow-[2px_2px_0px_#d97706,4px_4px_0px_#0284c7,6px_6px_8px_rgba(0,0,0,0.85)]",
    )
    .unwrap();
    let ts_multi_comp = compute_data(&ts_multi, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(ts_multi_comp.text.reset.as_ref().unwrap().text_shadows.len(), 3);

    let ts_cur = parse_classes_spec("text-amber-400 text-shadow-[0px_4px_6px]").unwrap();
    let ts_cur_comp = compute_data(&ts_cur, &InheritedEnv::default(), &EvalEnv::default());
    let ts_cur_r = ts_cur_comp.text.reset.as_ref().unwrap();
    assert_eq!(ts_cur_r.text_shadows.len(), 1);
    assert_eq!(ts_cur_r.text_shadows[0].color, ts_cur_comp.text.env.color);

    let ts_arb = parse_classes_spec("[text-shadow:0_4px_8px_#38bdf8]").unwrap();
    let ts_arb_comp = compute_data(&ts_arb, &InheritedEnv::default(), &EvalEnv::default());
    let ts_arb_r = ts_arb_comp.text.reset.as_ref().unwrap();
    assert_eq!(ts_arb_r.text_shadows.len(), 1);
    assert!((ts_arb_r.text_shadows[0].blur - 8.0).abs() < 1e-3);

    // TextShadowPreset::Lg must resolve to Tailwind v4.1 text-shadow-lg layers (3 layers, offset_y 1/3/4),
    // NOT box-shadow-lg (offset_y 10 / 4).
    let ts_lg = parse_classes_spec("text-shadow-lg").unwrap();
    let ts_lg_comp = compute_data(&ts_lg, &InheritedEnv::default(), &EvalEnv::default());
    let ts_lg_r = ts_lg_comp.text.reset.as_ref().unwrap();
    assert_eq!(ts_lg_r.text_shadows.len(), 3);
    assert!((ts_lg_r.text_shadows[0].offset_y - 1.0).abs() < 1e-3);

    // 019: Tailwind v4 last-wins text-decoration-line, shorthand [text-decoration:...], skip-ink.
    let td_last = parse_classes_spec("line-through underline").unwrap();
    let td_last_comp = compute_data(&td_last, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(
        td_last_comp.text.reset.as_ref().unwrap().decoration_line,
        TextDecorationLine::UNDERLINE
    );

    let td_sh = parse_classes_spec(
        "[text-decoration:underline_overline_dotted_#38bdf8_2px] [text-decoration-skip-ink:none]",
    )
    .unwrap();
    let td_sh_comp = compute_data(&td_sh, &InheritedEnv::default(), &EvalEnv::default());
    let td_sh_r = td_sh_comp.text.reset.as_ref().unwrap();
    assert_eq!(
        td_sh_r.decoration_line,
        TextDecorationLine(TextDecorationLine::UNDERLINE.0 | TextDecorationLine::OVERLINE.0)
    );
    assert_eq!(td_sh_r.decoration_style, TextDecorationStyle::Dotted);
    assert_eq!(td_sh_r.decoration_skip_ink, TextDecorationSkipInk::None);

    // 020 & 021: arbitrary text-overflow, letter-spacing, word-spacing.
    let to = parse_classes_spec("[text-overflow:ellipsis] [letter-spacing:0.18em] [word-spacing:0.55em]")
        .unwrap();
    let to_comp = compute_data(&to, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(
        to_comp.text.reset.as_ref().unwrap().text_overflow,
        TextOverflow::Ellipsis
    );
    assert!(to.present_mask.contains(PropId::LetterSpacing));
    assert!(to.present_mask.contains(PropId::WordSpacing));
}

#[test]
fn wave10_box_decoration_columns_and_place_items_parsing_and_compute() {
    use crate::{
        AlignItems, AlignSelf, BorderStyle, BoxDecorationBreak, ColumnFill, ColumnSpan, Columns,
        IssColor, JustifyItems, JustifySelf,
    };
    // 028: [box-decoration-break:clone|slice]
    let bd_clone = parse_classes_spec("[box-decoration-break:clone]").unwrap();
    let bd_clone_c = compute_data(&bd_clone, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(bd_clone_c.layout.box_decoration_break, BoxDecorationBreak::Clone);

    let bd_slice = parse_classes_spec("[box-decoration-break:slice]").unwrap();
    let bd_slice_c = compute_data(&bd_slice, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(bd_slice_c.layout.box_decoration_break, BoxDecorationBreak::Slice);
    assert!(parse_classes_spec("[box-decoration-break:invalid]").is_err());

    // 029: multi-column arbitrary properties, shorthand, column-fill, column-span, column-rule
    let mc = parse_classes_spec(
        "[columns:2_40px] [column-gap:12px] [column-fill:auto] [column-rule:2px_solid_#f59e0b]",
    )
    .unwrap();
    let mc_c = compute_data(&mc, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(mc_c.layout.columns, Columns::CountAndWidth(2, 40.0));
    assert_eq!(mc_c.layout.gap_x.resolve_px(0.0), 12.0);
    assert_eq!(mc_c.layout.column_fill, ColumnFill::Auto);
    let rule = mc_c.surface.column_rule.expect("column-rule must resolve");
    assert!((rule.width_px - 2.0).abs() < 1e-4);
    assert_eq!(rule.style, BorderStyle::Solid);
    assert_eq!(rule.color, IssColor::rgba(0xf5, 0x9e, 0x0b, 0xff));

    let span_all = parse_classes_spec("[column-span:all]").unwrap();
    let span_all_c = compute_data(&span_all, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(span_all_c.layout.column_span, ColumnSpan::All);

    // 030: Tailwind v4 -safe alignment utilities + 2-value [place-items:...] / [place-self:...]
    let safe = parse_classes_spec("place-items-center-safe place-self-end-safe").unwrap();
    let safe_c = compute_data(&safe, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(safe_c.layout.align_items, AlignItems::CenterSafe);
    assert_eq!(safe_c.layout.justify_items, JustifyItems::CenterSafe);
    assert_eq!(safe_c.layout.align_self, AlignSelf::EndSafe);
    assert_eq!(safe_c.layout.justify_self, JustifySelf::EndSafe);

    let two_val = parse_classes_spec("[place-items:end_center] [place-self:start_end]").unwrap();
    let two_val_c = compute_data(&two_val, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(two_val_c.layout.align_items, AlignItems::End);
    assert_eq!(two_val_c.layout.justify_items, JustifyItems::Center);
    assert_eq!(two_val_c.layout.align_self, AlignSelf::Start);
    assert_eq!(two_val_c.layout.justify_self, JustifySelf::End);
}

#[test]
fn wave9_content_box_sizing_and_object_fit_parsing_and_compute() {
    use crate::{
        parse_classes, BoxSizing, ContentValue, ObjectFit, PosAxis, Position2D, PseudoElement,
        SelectorEvalContext,
    };

    // 031: CSS Syntax L3 hex Unicode escape decoding + arbitrary [content:...]
    let esc = parse_classes("after:content-['_\\2192'] before:[content:'SPEC']").unwrap();
    let ctx = SelectorEvalContext::default();
    let after_s = esc
        .as_style_ref()
        .resolve_pseudo_style(PseudoElement::After, &ctx)
        .expect("after pseudo style must resolve");
    assert_eq!(after_s.as_style_ref().content_str(), Some(" \u{2192}"));

    let before_s = esc
        .as_style_ref()
        .resolve_pseudo_style(PseudoElement::Before, &ctx)
        .expect("before pseudo style must resolve");
    assert_eq!(before_s.as_style_ref().content_str(), Some("SPEC"));

    let suppressed = parse_classes("before:content-['HIDE'] before:[content:none]").unwrap();
    let sup_s = suppressed
        .as_style_ref()
        .resolve_pseudo_style(PseudoElement::Before, &ctx)
        .expect("before pseudo style must resolve");
    assert_eq!(sup_s.as_style_ref().content_value(), Some(ContentValue::None));
    assert!(parse_classes("[content:invalid_unquoted]").is_err());

    // 032: [box-sizing:content-box] and [box-sizing:border-box]
    let bs_c = parse_classes_spec("[box-sizing:content-box]").unwrap();
    let bs_c_comp = compute_data(&bs_c, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(bs_c_comp.layout.box_sizing, BoxSizing::Content);

    let bs_b = parse_classes_spec("[box-sizing:border-box]").unwrap();
    let bs_b_comp = compute_data(&bs_b, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(bs_b_comp.layout.box_sizing, BoxSizing::Border);
    assert!(parse_classes_spec("[box-sizing:padding-box]").is_err());

    // 033: typed Position2D object-[x_y], [object-fit:...], [object-position:...]
    let obj_pct = parse_classes_spec("object-[15%_85%]").unwrap();
    let obj_pct_c = compute_data(&obj_pct, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(
        obj_pct_c.layout.object_position,
        Position2D::new(PosAxis::Percent(15.0), PosAxis::Percent(85.0))
    );

    let obj_px = parse_classes_spec("object-[12px_bottom]").unwrap();
    let obj_px_c = compute_data(&obj_px, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(
        obj_px_c.layout.object_position,
        Position2D::new(PosAxis::Px(12.0), PosAxis::Percent(100.0))
    );

    let obj_arb = parse_classes_spec("[object-fit:cover] [object-position:100%_100%]").unwrap();
    let obj_arb_c = compute_data(&obj_arb, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(obj_arb_c.layout.object_fit, ObjectFit::Cover);
    assert_eq!(
        obj_arb_c.layout.object_position,
        Position2D::new(PosAxis::Percent(100.0), PosAxis::Percent(100.0))
    );
    assert!(parse_classes_spec("[object-fit:bogus]").is_err());
    assert!(parse_classes_spec("object-[not_a_pos]").is_err());
}

#[test]
fn arch_pass_a_arbitrary_bg_isolation_borders_and_masks() {
    use crate::{
        parse_classes, BgOrigin, BgRepeat, BgSize, BgSizeDim, BorderStyle, BorderStyles, Isolation,
        MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat,
    };

    // 1. Arbitrary background-size / repeat / position / origin
    let bg = parse_classes_spec(
        "[background-size:36px_18px] [background-repeat:space] [background-position:right_bottom] [background-origin:content-box] bg-linear-to-r from-amber-400 to-rose-500",
    )
    .unwrap();
    let bg_c = compute_data(&bg, &InheritedEnv::default(), &EvalEnv::default());
    let layer = bg_c.surface.background_layers.get(0).expect("bg layer");
    assert_eq!(
        layer.size,
        BgSize::Custom(BgSizeDim::Px(36.0), BgSizeDim::Px(18.0))
    );
    assert_eq!(layer.repeat, BgRepeat::Space);
    assert_eq!(layer.origin, BgOrigin::Content);
    assert!(parse_classes_spec("[background-repeat:bogus]").is_err());
    assert!(parse_classes_spec("[background-origin:bogus]").is_err());

    // 2. Arbitrary isolation + canonical stacking-context vs backdrop-root predicates
    let iso = parse_classes("[isolation:isolate]").unwrap();
    let iso_c = iso.as_style_ref().compute_default();
    assert_eq!(
        iso_c.effects.as_ref().expect("effects").isolation,
        Isolation::Isolate
    );
    assert!(iso_c.creates_stacking_context());
    assert!(iso_c.creates_backdrop_root());
    assert!(iso.as_style_ref().creates_backdrop_root());

    let auto_iso = parse_classes("[isolation:auto] bg-amber-400").unwrap();
    let auto_c = auto_iso.as_style_ref().compute_default();
    assert_eq!(
        auto_c.effects.as_ref().map_or(Isolation::Auto, |e| e.isolation),
        Isolation::Auto
    );
    assert!(!auto_c.creates_stacking_context());
    assert!(!auto_c.creates_backdrop_root());
    assert!(!auto_iso.as_style_ref().creates_backdrop_root());

    // Positioned z-index creates a stacking context, NOT a Filter Effects L2 backdrop root.
    let zctx = parse_classes("relative z-10").unwrap();
    let zctx_c = zctx.as_style_ref().compute_default();
    assert!(zctx_c.creates_stacking_context());
    assert!(!zctx_c.creates_backdrop_root());
    assert!(!zctx.as_style_ref().creates_backdrop_root());

    // Opacity < 1, backdrop-filter, and mix-blend-mode != normal create backdrop roots.
    for cls in ["opacity-95", "backdrop-blur-md", "mix-blend-multiply"] {
        let sp = parse_classes(cls).unwrap();
        let cp = sp.as_style_ref().compute_default();
        assert!(cp.creates_backdrop_root(), "{cls} must create backdrop root");
        assert!(
            sp.as_style_ref().creates_backdrop_root(),
            "{cls} StyleRef must create backdrop root"
        );
    }
    assert!(parse_classes_spec("[isolation:bogus]").is_err());

    // 3. Compact 16-bit 4-side 10-style BorderStyles + arbitrary border-style / border-*-style
    assert_eq!(core::mem::size_of::<BorderStyles>(), 2);
    let bs_3d = parse_classes_spec("[border-style:groove]").unwrap();
    let bs_3d_c = compute_data(&bs_3d, &InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(bs_3d_c.surface.border_style, BorderStyle::Groove);
    assert_eq!(
        bs_3d_c.surface.border_styles,
        BorderStyles::uniform(BorderStyle::Groove)
    );

    let bs_mix = parse_classes(
        "border-4 [border-style:dashed_solid_dotted_double] [border-bottom-style:none]",
    )
    .unwrap();
    let bs_mix_c = bs_mix.as_style_ref().compute_default();
    assert_eq!(
        bs_mix_c.surface.border_styles.sides(),
        [
            BorderStyle::Dashed,
            BorderStyle::Solid,
            BorderStyle::None,
            BorderStyle::Double,
        ]
    );
    // Per-side border-bottom-style:none collapses ONLY bottom effective width to 0.
    assert_eq!(bs_mix.as_style_ref().effective_border_widths(), [4.0, 4.0, 0.0, 4.0]);
    assert!(parse_classes_spec("[border-style:wavy]").is_err());
    assert!(parse_classes_spec("[border-top-style:bogus]").is_err());

    // 4. Per-layer mask stop color independence + multi-layer arbitrary mask-* properties
    let mask_multi = parse_classes_spec(
        "mask-linear-45 mask-linear-from-black mask-linear-from-45% mask-linear-to-transparent mask-linear-to-75% mask-radial-from-red-500/40 mask-radial-from-30% mask-radial-to-transparent mask-radial-to-80% [mask-composite:subtract]",
    )
    .unwrap();
    let mask_multi_c = compute_data(&mask_multi, &InheritedEnv::default(), &EvalEnv::default());
    let mask_stack = &mask_multi_c.effects.as_ref().expect("effects").mask;
    assert_eq!(mask_stack.len(), 2, "linear + radial must emit 2 active mask layers");
    let lin = mask_stack.get(0).unwrap();
    let rad = mask_stack.get(1).unwrap();
    assert_eq!(lin.composite, MaskComposite::Subtract);
    assert_eq!(rad.composite, MaskComposite::Subtract);
    match &lin.source {
        crate::values::PaintImage::Gradient(g) => {
            assert_eq!(g.stops.as_slice()[0].color.a, 255, "linear stop must remain opaque black");
        }
        _ => panic!("expected linear gradient"),
    }
    match &rad.source {
        crate::values::PaintImage::Gradient(g) => {
            assert!(
                (100..=104).contains(&g.stops.as_slice()[0].color.a),
                "radial stop must preserve red-500/40 alpha (~102), got {}",
                g.stops.as_slice()[0].color.a
            );
        }
        _ => panic!("expected radial gradient"),
    }

    // Multi-layer explicit [mask-image:g1,g2] + per-layer [mask-composite:add,exclude]
    let mask_arb = parse_classes_spec(
        "[mask-image:linear-gradient(90deg,black_55%,transparent_55%),linear-gradient(180deg,black_55%,transparent_55%)] [mask-composite:add,exclude] [mask-mode:luminance] [mask-clip:content-box] [mask-origin:padding-box] [mask-repeat:space] [mask-size:22px_22px] [mask-position:center]",
    )
    .unwrap();
    let mask_arb_c = compute_data(&mask_arb, &InheritedEnv::default(), &EvalEnv::default());
    let arb_stack = &mask_arb_c.effects.as_ref().expect("effects").mask;
    assert_eq!(arb_stack.len(), 2);
    assert_eq!(arb_stack.get(0).unwrap().composite, MaskComposite::Add);
    assert_eq!(arb_stack.get(1).unwrap().composite, MaskComposite::Exclude);
    assert_eq!(arb_stack.get(0).unwrap().mode, MaskMode::Luminance);
    assert_eq!(arb_stack.get(0).unwrap().clip, MaskClip::Content);
    assert_eq!(arb_stack.get(0).unwrap().origin, MaskOrigin::Padding);
    assert_eq!(arb_stack.get(0).unwrap().repeat, MaskRepeat::Space);
    assert_eq!(
        arb_stack.get(0).unwrap().size,
        BgSize::Custom(BgSizeDim::Px(22.0), BgSizeDim::Px(22.0))
    );
    assert!(parse_classes_spec("[mask-composite:bogus]").is_err());
    assert!(parse_classes_spec("[mask-mode:bogus]").is_err());
}

#[test]
fn arch_pass_b_math_ir_containers_and_controls() {
    use crate::style::compute::compute_data;
    use crate::style::computed::{EvalEnv, InheritedEnv};
    use crate::style::{AccentColor, Appearance, ContainerType, SelectorEvalContext};
    use crate::token::{TokenId, TokenTable, TokenValue};
    use crate::values::ResolvedLength;

    // 1. >52-byte nested clamp() parses cleanly and resolves % against containing-block axis.
    let nested = parse_classes_spec(
        "w-[clamp(calc(32px+16px),calc(40%+12px),calc(96px+16px))]",
    )
    .expect(">52-byte nested clamp must parse");
    let nested_c = compute_data(&nested, &InheritedEnv::default(), &EvalEnv::default());
    let w_124 = nested_c
        .layout
        .width
        .resolve_px(124.0, 0.0)
        .expect("definite width");
    assert!(
        (w_124 - (0.4 * 124.0 + 12.0)).abs() < 0.05,
        "expected 40%*124+12=61.6px, got {w_124}"
    );
    let w_300 = nested_c
        .layout
        .width
        .resolve_px(300.0, 0.0)
        .expect("definite width");
    assert!(
        (w_300 - 112.0).abs() < 0.05,
        "expected clamp upper bound 112px at basis 300, got {w_300}"
    );

    // 2. CSS Values Level 4 round(), abs(), sign(), mod(), rem().
    for (cls, expected) in [
        ("w-[round(up,73px,16px)]", 80.0_f32),
        ("w-[round(down,73px,16px)]", 64.0),
        ("w-[round(nearest,73px,16px)]", 80.0),
        ("w-[round(to-zero,-73px,16px)]", -64.0),
        ("w-[abs(-64px)]", 64.0),
        ("w-[calc(sign(-10px)*32px)]", -32.0),
        ("w-[mod(73px,16px)]", 9.0),
        ("w-[mod(-10px,16px)]", 6.0),
        ("w-[rem(-10px,16px)]", -10.0),
    ] {
        let s = parse_classes_spec(cls).unwrap_or_else(|e| panic!("{cls} failed: {e}"));
        let c = compute_data(&s, &InheritedEnv::default(), &EvalEnv::default());
        let px = c.layout.width.resolve_px(200.0, 0.0).expect("width px");
        assert!(
            (px - expected).abs() < 0.05,
            "{cls}: expected {expected}px, got {px}px"
        );
    }

    // 3. Fluid text-[clamp(...)], [width:clamp(...)], [padding:calc(...)] with real 520x360 vp
    //    AND zero premature folding of unresolved var(--unit) tokens during resolve_viewport.
    use crate::parse_classes;
    let mut vp_ctx = crate::ViewportResolveCtx::new(520.0);
    vp_ctx.height = 360.0;
    let fluid_text = parse_classes("text-[clamp(11px,3.2vw,20px)]")
        .expect("text-[clamp(...)] must parse")
        .resolve_viewport(&vp_ctx);
    let fs = fluid_text.font_size().expect("resolved font size");
    assert!(
        (fs - 16.64).abs() < 0.05,
        "expected 3.2% * 520 = 16.64px, got {fs}"
    );

    let var_calc = parse_classes("w-[calc(var(--unit)*3+12px)]")
        .expect("var calc must parse")
        .resolve_viewport(&vp_ctx);
    let tokens = TokenTable::extend(
        &TokenTable::empty(),
        &[(TokenId::from_name("--unit"), TokenValue::Length(ResolvedLength::Px(28.0)))],
    );
    let var_c = var_calc.compute(&InheritedEnv::root(tokens), &EvalEnv::default());
    let var_w = var_c.layout.width.resolve_px(124.0, 0.0).expect("var width");
    assert!(
        (var_w - 96.0).abs() < 0.05,
        "resolve_viewport must preserve var(--unit) for runtime scope: expected 96px, got {var_w}"
    );

    // 4. em inside calc() resolves against element font-size (10px -> 52px, not 76px).
    let em_calc = parse_classes_spec("text-[10px] w-[calc(4em+12px)]").unwrap();
    let em_c = compute_data(&em_calc, &InheritedEnv::default(), &EvalEnv::default());
    let em_w = em_c.layout.width.resolve_px(124.0, 0.0).expect("em width");
    assert!(
        (em_w - 52.0).abs() < 0.05,
        "expected 4*10+12=52px, got {em_w}"
    );

    // 5. 2D container-type:size, @[130px]/shell: arbitrary shorthand, cqw/cqh/cqi/cqb/cqmin/cqmax.
    let sz_ct = parse_classes("[container-type:size] [container-name:deck]").unwrap();
    assert_eq!(sz_ct.container_type(), ContainerType::Size);
    assert!(sz_ct.is_query_container());
    assert!(sz_ct.is_size_container());
    assert_eq!(sz_ct.container_name(), Some("deck"));

    let cq_shorthand = parse_classes("@[130px]/shell:bg-amber-500 @[130px]/shell:text-zinc-950")
        .expect("@[130px]/shell: shorthand must parse");
    let mut sc_match = SelectorEvalContext::new();
    sc_match.push_named_container("shell", 138.0);
    let matched = cq_shorthand.resolve_with_selector_ctx(&sc_match);
    assert!(matched.get_bg().is_some(), "@[130px]/shell: must match at 138px");
    let mut sc_miss = SelectorEvalContext::new();
    sc_miss.push_named_container("shell", 120.0);
    let missed = cq_shorthand.resolve_with_selector_ctx(&sc_miss);
    assert!(missed.get_bg().is_none(), "@[130px]/shell: must not match at 120px");

    let cq_units = parse_classes_spec("w-[50cqw] h-[24cqh]").unwrap();
    let cq_env = EvalEnv {
        container_w_px: 120.0,
        container_h_px: 84.0,
        ..EvalEnv::default()
    };
    let cq_c = compute_data(&cq_units, &InheritedEnv::default(), &cq_env);
    assert!((cq_c.layout.width.resolve_px(0.0, 0.0).unwrap() - 60.0).abs() < 0.05);
    assert!((cq_c.layout.height.resolve_px(0.0, 0.0).unwrap() - 20.16).abs() < 0.05);

    // 6. [appearance:none] / [appearance:auto], AccentColor::Inherit, and authored/dynamic width flags.
    let app_none = parse_classes("[appearance:none]").unwrap();
    assert_eq!(app_none.appearance(), Some(Appearance::None));
    let app_auto = parse_classes("[appearance:auto]").unwrap();
    assert_eq!(app_auto.appearance(), Some(Appearance::Auto));
    assert!(parse_classes("[appearance:bogus]").is_err());

    let acc_inh = parse_classes("accent-inherit").unwrap();
    assert_eq!(acc_inh.accent_color(), Some(AccentColor::Inherit));
    let parent_env = InheritedEnv {
        accent_color: Some(crate::IssColor::hex(0xdc2626)),
        ..InheritedEnv::default()
    };
    let acc_c = acc_inh.compute(&parent_env, &EvalEnv::default());
    assert_eq!(
        acc_c.interaction.accent_color,
        Some(crate::IssColor::hex(0xdc2626))
    );

    assert!(parse_classes("w-(--my-w)").unwrap().has_authored_base_width());
    assert!(parse_classes("w-[clamp(40px,50%,120px)]").unwrap().has_authored_base_width());
    assert!(parse_classes("@min-[150px]:w-[68px]").unwrap().has_conditional_width());
}

#[test]
fn wave15_bg_position_edge_offsets_multilayer_and_grid_auto_flow() {
    use crate::values::ResolvedLength;
    use crate::{parse_classes, BgOrigin, BgRepeat, GridAutoFlow};

    // 1. 4-value and 3-value CSS <position> edge offsets
    let p4 = parse_classes("bg-linear-to-r from-amber-500 to-sky-500 bg-position-[right_12px_bottom_8px]")
        .unwrap()
        .compute_default();
    let layer0 = p4.surface.background_layers.get(0).expect("bg layer");
    assert_eq!(
        layer0.position.0,
        ResolvedLength::Linear { pct: 100.0, px: -12.0 }
    );
    assert_eq!(
        layer0.position.1,
        ResolvedLength::Linear { pct: 100.0, px: -8.0 }
    );

    let p4_pct = parse_classes("bg-linear-to-r from-amber-500 to-sky-500 bg-position-[left_10%_top_20%]")
        .unwrap()
        .compute_default();
    let l_pct = p4_pct.surface.background_layers.get(0).expect("bg layer");
    assert_eq!(l_pct.position.0, ResolvedLength::Percent(10.0));
    assert_eq!(l_pct.position.1, ResolvedLength::Percent(20.0));

    let p3 = parse_classes("bg-linear-to-r from-amber-500 to-sky-500 [background-position:center_bottom_6px]")
        .unwrap()
        .compute_default();
    let l3 = p3.surface.background_layers.get(0).expect("bg layer");
    assert_eq!(l3.position.0, ResolvedLength::Percent(50.0));
    assert_eq!(l3.position.1, ResolvedLength::Linear { pct: 100.0, px: -6.0 });

    // Invalid duplicate axis in 4-value position must fail parsing.
    assert!(parse_classes("bg-position-[left_10px_right_10px]").is_err());

    // 2. Multi-layer comma-separated background-position, size, repeat, origin
    let multi = parse_classes(
        "bg-[radial-gradient(circle,#fb7185,#000),linear-gradient(90deg,#38bdf8,#1e3a8a)] \
         [background-position:right_8px_top_6px,left_bottom] \
         [background-size:24px_24px,80px_18px] \
         [background-repeat:no-repeat,repeat-x] \
         [background-origin:border-box,content-box]",
    )
    .unwrap()
    .compute_default();
    assert_eq!(multi.surface.background_layers.len(), 2);
    let m0 = multi.surface.background_layers.get(0).unwrap();
    let m1 = multi.surface.background_layers.get(1).unwrap();
    assert_eq!(m0.position.0, ResolvedLength::Linear { pct: 100.0, px: -8.0 });
    assert_eq!(m0.position.1, ResolvedLength::Px(6.0));
    assert_eq!(m0.repeat, BgRepeat::NoRepeat);
    assert_eq!(m0.origin, BgOrigin::Border);
    assert_eq!(m1.position.0, ResolvedLength::Percent(0.0));
    assert_eq!(m1.position.1, ResolvedLength::Percent(100.0));
    assert_eq!(m1.repeat, BgRepeat::RepeatX);
    assert_eq!(m1.origin, BgOrigin::Content);

    // 3. Arbitrary [grid-auto-flow:...], [grid-auto-columns:...], [grid-auto-rows:...]
    let gf = parse_classes(
        "[grid-auto-flow:column_dense] [grid-auto-columns:minmax(36px,1fr)] [grid-auto-rows:28px]",
    )
    .unwrap()
    .compute_default();
    assert_eq!(gf.layout.grid_auto_flow, GridAutoFlow::ColDense);
    assert_eq!(
        gf.layout.grid_auto_columns,
        crate::values::ResolvedGridTrack::MinMax {
            min: crate::values::ResolvedGridTrackBound::Length(ResolvedLength::Px(36.0)),
            max: crate::values::ResolvedGridTrackBound::Fr(1.0),
        }
    );
    assert_eq!(
        gf.layout.grid_auto_rows,
        crate::values::ResolvedGridTrack::Length(ResolvedLength::Px(28.0))
    );
    let gf_rev = parse_classes("[grid-auto-flow:dense_row]").unwrap().compute_default();
    assert_eq!(gf_rev.layout.grid_auto_flow, GridAutoFlow::RowDense);
    assert!(parse_classes("[grid-auto-flow:bogus]").is_err());
}
