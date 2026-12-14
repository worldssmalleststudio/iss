//! Milestone 18 unit tests: pseudo-elements, form states, ARIA/data attributes,
//! RTL/LTR logical property flipping, and media preferences across parser, typed builders,
//! IR resolution, and CSS emission.

use crate::palette;
use crate::style::{
    AnimationPreset, Clear, ContentValue, FlexDirection, Float, IssContrast, IssDirection,
    IssStyle, NodeAttr, NodeStateFlags, PseudoElement, SelectorEvalContext, TextAlign,
    ViewportResolveCtx,
};
use crate::parse_classes;

use super::assert_tw_eq;

#[test]
fn pseudo_elements_parse_typed_and_css_rules() {
    assert_tw_eq(
        "relative before:content-['NEW'] before:text-sky-400 after:content-[''] after:absolute after:inset-y-0 after:left-0 after:w-1 after:bg-emerald-500",
        IssStyle::new()
            .relative()
            .before(|s| s.content("NEW").text_color(palette::SKY_400))
            .after(|s| {
                s.content("")
                    .absolute()
                    .inset_y(0)
                    .left(0)
                    .w(1)
                    .bg(palette::EMERALD_500)
            }),
    );

    assert_tw_eq(
        "placeholder:text-zinc-500 placeholder:italic marker:text-sky-400 selection:bg-fuchsia-300 selection:text-fuchsia-900",
        IssStyle::new()
            .placeholder(|s| s.text_color(palette::ZINC_500).italic())
            .marker(|s| s.text_color(palette::SKY_400))
            .selection(|s| s.bg(palette::FUCHSIA_300).text_color(palette::FUCHSIA_900)),
    );

    assert_tw_eq(
        "first-line:uppercase first-line:tracking-widest first-letter:text-5xl first-letter:font-bold first-letter:mr-3 first-letter:float-left",
        IssStyle::new()
            .first_line(|s| s.uppercase().tracking_widest())
            .first_letter(|s| s.text_5xl().font_bold().mr(3).float_left()),
    );

    assert_tw_eq(
        "file:bg-sky-600 file:text-white file:rounded-lg backdrop:bg-zinc-950",
        IssStyle::new()
            .file(|s| s.bg(palette::SKY_600).text_color(palette::WHITE).rounded_lg())
            .backdrop(|s| s.bg(palette::ZINC_950)),
    );

    // Stacked pseudo-elements (hover:before:, group-hover:after:, rtl:before:)
    let stacked = parse_classes("hover:before:bg-sky-500 group-hover:after:text-white rtl:before:content-['R']").unwrap();
    assert_eq!(
        stacked,
        IssStyle::new()
            .hover(|s| s.before(|b| b.bg(palette::SKY_500)))
            .group_hover(|s| s.after(|a| a.text_color(palette::WHITE)))
            .rtl(|s| s.before(|b| b.content("R")))
    );

    // Verify exact Tailwind v4 CSS rules for pseudo-elements
    let css_s = parse_classes(
        "before:content-['*'] placeholder:text-zinc-400 marker:text-sky-400 selection:bg-sky-500 \
         first-line:uppercase first-letter:font-bold file:bg-zinc-800 backdrop:bg-zinc-950",
    )
    .unwrap();
    let rules = css_s.to_css_rules(".el").join("\n");
    assert!(rules.contains(".el::before"), "{rules}");
    assert!(rules.contains(".el::placeholder"), "{rules}");
    assert!(rules.contains(".el::marker") && rules.contains(".el *::marker"), "{rules}");
    assert!(rules.contains(".el::selection") && rules.contains(".el *::selection"), "{rules}");
    assert!(rules.contains(".el::first-line"), "{rules}");
    assert!(rules.contains(".el::first-letter"), "{rules}");
    assert!(rules.contains(".el::file-selector-button"), "{rules}");
    assert!(rules.contains(".el::backdrop"), "{rules}");

    // Host style resolution must NOT apply pseudo-element ops onto the host itself
    let host = parse_classes("bg-zinc-900 before:bg-sky-500 before:content-['HI']").unwrap();
    let resolved_host = host.resolve_with_selector_ctx(&SelectorEvalContext::new());
    assert_eq!(resolved_host.as_style_ref().bg(), Some(palette::ZINC_900));
    let before = host
        .resolve_pseudo_style(PseudoElement::Before, &SelectorEvalContext::new())
        .expect("before style");
    assert_eq!(before.as_style_ref().bg(), Some(palette::SKY_500));
    assert_eq!(before.as_style_ref().content_value(), Some(ContentValue::Text));
    assert_eq!(before.as_style_ref().content_str(), Some("HI"));
}

#[test]
fn form_states_aria_and_data_variants_eval_and_css() {
    // All standalone form states
    assert_tw_eq(
        "focus-within:border-sky-500 checked:bg-emerald-600 indeterminate:bg-amber-500 default:border-zinc-500 \
         required:border-amber-400 valid:border-emerald-500 invalid:border-rose-500 in-range:text-emerald-400 \
         out-of-range:text-rose-400 placeholder-shown:text-zinc-500 autofill:bg-sky-950 read-only:bg-zinc-800 \
         open:bg-zinc-900 inert:opacity-50 visited:text-violet-400 target:border-sky-400 enabled:bg-sky-600",
        IssStyle::new()
            .focus_within(|s| s.border_color(palette::SKY_500))
            .checked(|s| s.bg(palette::EMERALD_600))
            .indeterminate(|s| s.bg(palette::AMBER_500))
            .default_state(|s| s.border_color(palette::ZINC_500))
            .required(|s| s.border_color(palette::AMBER_400))
            .valid(|s| s.border_color(palette::EMERALD_500))
            .invalid(|s| s.border_color(palette::ROSE_500))
            .in_range(|s| s.text_color(palette::EMERALD_400))
            .out_of_range(|s| s.text_color(palette::ROSE_400))
            .placeholder_shown(|s| s.text_color(palette::ZINC_500))
            .autofill(|s| s.bg(palette::SKY_950))
            .read_only(|s| s.bg(palette::ZINC_800))
            .open(|s| s.bg(palette::ZINC_900))
            .inert(|s| s.opacity(50))
            .visited(|s| s.text_color(palette::VIOLET_400))
            .target(|s| s.border_color(palette::SKY_400))
            .enabled(|s| s.bg(palette::SKY_600)),
    );

    // Built-in & arbitrary ARIA + Data + combinators
    let s = parse_classes(
        "bg-zinc-900 aria-expanded:bg-sky-600 aria-selected:text-white aria-[sort=ascending]:border-emerald-400 \
         data-[active]:bg-indigo-600 data-[state=open]:border-sky-400 data-[size=\"lg\"]:p-4 \
         group-aria-expanded:text-sky-300 peer-data-[error]:border-rose-500 \
         has-data-[checked]:bg-emerald-950 not-aria-disabled:opacity-100",
    )
    .unwrap();
    assert_eq!(
        s,
        IssStyle::new()
            .bg(palette::ZINC_900)
            .aria_expanded(|v| v.bg(palette::SKY_600))
            .aria_selected(|v| v.text_color(palette::WHITE))
            .aria("sort=ascending", |v| v.border_color(palette::EMERALD_400))
            .data("active", |v| v.bg(palette::INDIGO_600))
            .data("state=open", |v| v.border_color(palette::SKY_400))
            .data("size=\"lg\"", |v| v.p(4))
            .group_aria("expanded=true", |v| v.text_color(palette::SKY_300))
            .peer_data("error", |v| v.border_color(palette::ROSE_500))
            .has_data("checked", |v| v.bg(palette::EMERALD_950))
            .not_aria("disabled=true", |v| v.opacity(100))
    );

    let ctx = SelectorEvalContext::new()
        .with_aria("expanded", "true")
        .with_aria("sort", "ascending")
        .with_data("state", "open")
        .with_data("size", "lg")
        .with_group_attr(crate::NodeAttr::aria("expanded", "true"))
        .with_peer_attr(crate::NodeAttr::data_flag("error"))
        .with_descendant_attr(crate::NodeAttr::data_flag("checked"));
    let resolved = s.resolve_with_selector_ctx(&ctx);
    assert_eq!(resolved.as_style_ref().bg(), Some(palette::EMERALD_950));
    assert_eq!(resolved.as_style_ref().border_color(), Some(palette::ROSE_500));
    assert_eq!(resolved.as_style_ref().pad_top(), Some(16.0));
    assert_eq!(resolved.as_style_ref().text_color(), Some(palette::SKY_300));
    assert_eq!(resolved.as_style_ref().opacity(), Some(1.0));

    // CSS rules check for ARIA, data, open, inert
    let css = parse_classes("open:bg-zinc-900 inert:opacity-50 aria-expanded:bg-sky-600 data-[state=open]:border-sky-400")
        .unwrap()
        .to_css_rules(".x")
        .join("\n");
    assert!(css.contains(":is([open], :popover-open, :open)"), "{css}");
    assert!(css.contains(":is([inert], [inert] *)"), "{css}");
    assert!(css.contains("[aria-expanded=\"true\"]"), "{css}");
    assert!(css.contains("[data-state=\"open\"]"), "{css}");
}

#[test]
fn rtl_logical_flipping_idempotency_and_media_preferences() {
    let logical = parse_classes(
        "flex-row ps-6 pe-2 ms-4 me-1 start-3 end-1 border-s-4 border-e-2 border-s-sky-500 border-e-rose-500 \
         rounded-s-xl text-start rtl:bg-indigo-700 ltr:bg-zinc-800",
    )
    .unwrap();
    assert_eq!(
        logical,
        IssStyle::new()
            .flex_row()
            .ps(6)
            .pe(2)
            .ms(4)
            .me(1)
            .start(3)
            .end(1)
            .border_s_4()
            .border_e_2()
            .border_s_color(palette::SKY_500)
            .border_e_color(palette::ROSE_500)
            .rounded_s_xl()
            .text_start()
            .rtl(|s| s.bg(palette::INDIGO_700))
            .ltr(|s| s.bg(palette::ZINC_800))
    );

    // Inline CSS emits W3C logical declarations in LTR
    let inline_css = logical.to_inline_css();
    assert!(inline_css.contains("padding-inline-start: 24px"), "{inline_css}");
    assert!(inline_css.contains("padding-inline-end: 8px"), "{inline_css}");
    assert!(inline_css.contains("margin-inline-start: 16px"), "{inline_css}");
    assert!(inline_css.contains("border-inline-start-width: 4px"), "{inline_css}");
    assert!(inline_css.contains("border-start-start-radius: 12px"), "{inline_css}");
    assert!(inline_css.contains("border-end-start-radius: 12px"), "{inline_css}");

    // LTR viewport resolution
    let ltr_vp = ViewportResolveCtx::new(800.0);
    let ltr = logical.resolve_viewport(&ltr_vp);
    assert_eq!(ltr.as_style_ref().bg(), Some(palette::ZINC_800));
    assert_eq!(ltr.as_style_ref().resolved_padding(), [0.0, 8.0, 0.0, 24.0]);
    assert_eq!(ltr.as_style_ref().resolved_margin(), [0.0, 4.0, 0.0, 16.0]);
    assert_eq!(ltr.as_style_ref().resolved_border_widths(), [0.0, 2.0, 0.0, 4.0]);
    assert_eq!(ltr.as_style_ref().authored_border_radius().as_authored_raw(), [12.0, 0.0, 0.0, 12.0]);
    assert_eq!(ltr.as_style_ref().flex_direction(), Some(FlexDirection::Row));
    assert_eq!(ltr.as_style_ref().text_align(), Some(TextAlign::Start));

    // RTL viewport resolution flips ALL logical sides + flex-row + text-start!
    let mut rtl_vp = ViewportResolveCtx::new(800.0);
    rtl_vp.direction = IssDirection::Rtl;
    let mut rtl = logical.resolve_viewport(&rtl_vp);
    assert_eq!(rtl.as_style_ref().bg(), Some(palette::INDIGO_700));
    assert_eq!(rtl.as_style_ref().resolved_padding(), [0.0, 24.0, 0.0, 8.0]);
    assert_eq!(rtl.as_style_ref().resolved_margin(), [0.0, 16.0, 0.0, 4.0]);
    assert_eq!(rtl.as_style_ref().resolved_border_widths(), [0.0, 4.0, 0.0, 2.0]);
    assert_eq!(rtl.as_style_ref().authored_border_radius().as_authored_raw(), [0.0, 12.0, 12.0, 0.0]);
    assert_eq!(rtl.as_style_ref().flex_direction(), Some(FlexDirection::RowReverse));
    assert_eq!(rtl.as_style_ref().text_align(), Some(TextAlign::Right));
    // Verify idempotency (second flip is a no-op)
    let before_second = rtl.clone();
    rtl.flip_logical_for_rtl();
    assert_eq!(rtl, before_second);

    // Media preferences
    let media = parse_classes(
        "animate-bounce motion-reduce:animate-none border border-zinc-700 contrast-more:border-2 \
         contrast-more:border-white forced-colors:border-sky-400 portrait:bg-violet-700 landscape:bg-emerald-700 \
         print:hidden noscript:bg-amber-700 starting:opacity-0",
    )
    .unwrap();
    let mut vp_reduced = ViewportResolveCtx::new(400.0);
    vp_reduced.height = 600.0; // portrait
    vp_reduced.reduced_motion = true;
    vp_reduced.contrast = IssContrast::More;
    vp_reduced.forced_colors = true;
    let res = media.resolve_viewport(&vp_reduced);
    assert_eq!(res.as_style_ref().get_animation(), Some(AnimationPreset::None));
    assert_eq!(res.as_style_ref().uniform_border_width(), Some(2.0));
    assert_eq!(res.as_style_ref().border_color(), Some(palette::SKY_400));
    assert_eq!(res.as_style_ref().bg(), Some(palette::VIOLET_700));

    let mut vp_land = ViewportResolveCtx::new(800.0);
    vp_land.height = 400.0; // landscape
    let res_land = media.resolve_viewport(&vp_land);
    assert_eq!(res_land.as_style_ref().get_animation(), Some(AnimationPreset::Bounce));
    assert_eq!(res_land.as_style_ref().bg(), Some(palette::EMERALD_700));

    // Starting-style state & CSS emission
    let st_res = media.resolve_with_selector_ctx(&SelectorEvalContext::new().with_self_states(NodeStateFlags::STARTING));
    assert_eq!(st_res.as_style_ref().opacity(), Some(0.0));
    let media_css = media.to_css_rules(".m").join("\n");
    assert!(media_css.contains("@media (prefers-reduced-motion: reduce)"), "{media_css}");
    assert!(media_css.contains("@media (prefers-contrast: more)"), "{media_css}");
    assert!(media_css.contains("@media (forced-colors: active)"), "{media_css}");
    assert!(media_css.contains("@media (orientation: portrait)"), "{media_css}");
    assert!(media_css.contains("@media (orientation: landscape)"), "{media_css}");
    assert!(media_css.contains("@media print"), "{media_css}");
    assert!(media_css.contains("@media (scripting: none)"), "{media_css}");
    assert!(media_css.contains("@starting-style"), "{media_css}");
}

#[test]
fn milestone18_opt_tailwind_v4_discrepancy_audit() {
    // 1. Bare Tailwind v4 `data-<name>:*` shorthand + relational combinators alongside bracketed `data-[...]:*`
    let bare = parse_classes(
        "bg-zinc-900 data-active:bg-sky-500 data-open:block data-disabled:opacity-50 \
         group-data-open:text-white group-data-open/menu:border-sky-400 \
         peer-data-active:bg-emerald-700 in-data-open:rounded-xl not-in-data-closed:p-2 \
         has-data-active:border-amber-400 not-data-open:text-zinc-400 data-[state=open]:border-2",
    )
    .unwrap();
    let bare_typed = IssStyle::new()
        .bg(palette::ZINC_900)
        .data("active", |s| s.bg(palette::SKY_500))
        .data("open", |s| s.block())
        .data("disabled", |s| s.opacity(50))
        .group_data("open", |s| s.text_color(palette::WHITE))
        .group_data_named("open", "menu", |s| s.border_color(palette::SKY_400))
        .peer_data("active", |s| s.bg(palette::EMERALD_700))
        .in_data("open", |s| s.rounded_xl())
        .not_in_data("closed", |s| s.p(2))
        .has_data("active", |s| s.border_color(palette::AMBER_400))
        .not_data("open", |s| s.text_color(palette::ZINC_400))
        .data("state=open", |s| s.border_2());
    assert_eq!(bare, bare_typed);

    let mut ctx = SelectorEvalContext::new()
        .with_data_flag("active")
        .with_data("state", "open")
        .with_group_attr(NodeAttr::data_flag("open"))
        .with_peer_attr(NodeAttr::data_flag("active"))
        .with_ancestor_attr(NodeAttr::data_flag("open"))
        .with_descendant_attr(NodeAttr::data_flag("active"));
    ctx.push_named_group_attrs("menu", &[NodeAttr::data_flag("open")]);
    let res = bare.resolve_with_selector_ctx(&ctx);
    assert_eq!(res.as_style_ref().bg(), Some(palette::EMERALD_700));
    assert_eq!(res.as_style_ref().text_color(), Some(palette::ZINC_400));
    assert_eq!(res.as_style_ref().border_color(), Some(palette::AMBER_400));
    assert_eq!(res.as_style_ref().resolved_padding(), [8.0; 4]);
    assert_eq!(res.as_style_ref().uniform_border_width(), Some(2.0));

    let bare_css = bare.to_css_rules(".d").join("\n");
    assert!(bare_css.contains(".d[data-active]"), "{bare_css}");
    assert!(bare_css.contains(":where(.group)[data-open] .d"), "{bare_css}");
    assert!(bare_css.contains(":where(.group\\/menu)[data-open] .d"), "{bare_css}");
    assert!(bare_css.contains(":where(.peer)[data-active] ~ .d"), "{bare_css}");
    assert!(bare_css.contains(":not(:where([data-closed]) *)"), "{bare_css}");

    // 2. Strict `aria-*` ="true" matching (rejects "false") + `not-aria-*` / `has-aria-*`
    let aria_s = parse_classes(
        "bg-zinc-900 aria-expanded:bg-sky-700 not-aria-expanded:border-rose-500 \
         has-aria-selected:rounded-xl group-aria-busy:opacity-50 peer-aria-checked:p-4",
    )
    .unwrap();
    let false_ctx = SelectorEvalContext::new().with_aria("expanded", "false");
    let false_res = aria_s.resolve_with_selector_ctx(&false_ctx);
    assert_eq!(false_res.as_style_ref().bg(), Some(palette::ZINC_900));
    assert_eq!(false_res.as_style_ref().border_color(), Some(palette::ROSE_500));

    let true_ctx = SelectorEvalContext::new()
        .with_aria("expanded", "true")
        .with_descendant_attr(NodeAttr::aria("selected", "true"))
        .with_group_attr(NodeAttr::aria("busy", "true"))
        .with_peer_attr(NodeAttr::aria("checked", "true"));
    let true_res = aria_s.resolve_with_selector_ctx(&true_ctx);
    assert_eq!(true_res.as_style_ref().bg(), Some(palette::SKY_700));
    assert_eq!(true_res.as_style_ref().border_color(), None);
    assert_eq!(true_res.as_style_ref().opacity(), Some(0.5));
    assert_eq!(true_res.as_style_ref().resolved_padding(), [16.0; 4]);

    // 3. Tailwind v4 automatic `before:` / `after:` default `content: ""` + explicit `content-none`
    let auto_before = parse_classes("before:block before:w-2 before:h-2 before:bg-sky-400").unwrap();
    let auto_css = auto_before.to_css_rules(".ab").join("\n");
    assert!(auto_css.contains(r#"content: "";"#), "{auto_css}");
    let suppressed = parse_classes("before:content-none before:w-2 before:bg-sky-400").unwrap();
    let sup_css = suppressed.to_css_rules(".sp").join("\n");
    assert!(sup_css.contains("content: none"), "{sup_css}");
    assert!(!sup_css.contains(r#"content: "";"#), "{sup_css}");

    // 4. Complete RTL logical flipping including `scroll-ms`/`me`/`ps`/`pe` + strict idempotency
    let scroll_log = parse_classes(
        "scroll-ms-4 scroll-me-2 scroll-ps-6 scroll-pe-1 float-start clear-end text-end",
    )
    .unwrap();
    assert_eq!(
        scroll_log,
        IssStyle::new()
            .scroll_ms(4)
            .scroll_me(2)
            .scroll_ps(6)
            .scroll_pe(1)
            .float_start()
            .clear_end()
            .text_end()
    );
    let scroll_css = scroll_log.to_inline_css();
    assert!(scroll_css.contains("scroll-margin-inline-start: 16px"), "{scroll_css}");
    assert!(scroll_css.contains("scroll-margin-inline-end: 8px"), "{scroll_css}");
    assert!(scroll_css.contains("scroll-padding-inline-start: 24px"), "{scroll_css}");
    assert!(scroll_css.contains("scroll-padding-inline-end: 4px"), "{scroll_css}");

    let mut flipped = scroll_log.clone();
    flipped.flip_logical_for_rtl();
    let sm = flipped.as_style_ref().scroll_margin();
    assert_eq!(sm.top, None);
    assert_eq!(sm.right, Some(crate::IssLength::Px(16.0)));
    assert_eq!(sm.bottom, None);
    assert_eq!(sm.left, Some(crate::IssLength::Px(8.0)));
    let sp = flipped.as_style_ref().scroll_padding();
    assert_eq!(sp.top, None);
    assert_eq!(sp.right, Some(crate::IssLength::Px(24.0)));
    assert_eq!(sp.bottom, None);
    assert_eq!(sp.left, Some(crate::IssLength::Px(4.0)));
    assert_eq!(flipped.as_style_ref().float(), Some(Float::Right));
    assert_eq!(flipped.as_style_ref().clear(), Some(Clear::Left));
    assert_eq!(flipped.as_style_ref().text_align(), Some(TextAlign::Left));
    let snapshot = flipped.clone();
    flipped.flip_logical_for_rtl();
    assert_eq!(flipped, snapshot, "RTL logical flip must be strictly idempotent");

    // 5. Stacked variants & `IssStyle::mix()` fidelity
    let stacked = parse_classes(
        "dark:before:bg-sky-400 hover:after:text-white rtl:before:ml-2 dark:placeholder:text-zinc-500 \
         md:marker:text-emerald-400 dark:data-[state=open]:border-sky-400 motion-reduce:animate-none",
    )
    .unwrap();
    let mixed = parse_classes("p-2 bg-zinc-900").unwrap().mix(&stacked);
    let mut sctx = SelectorEvalContext::new()
        .with_self_states(NodeStateFlags::HOVER)
        .with_data("state", "open")
        .with_direction(IssDirection::Rtl)
        .with_reduced_motion(true);
    sctx.is_dark = Some(true);
    sctx.viewport_width = Some(800.0);

    let main_res = mixed.resolve_with_selector_ctx(&sctx);
    assert_eq!(main_res.as_style_ref().border_color(), Some(palette::SKY_400));
    assert_eq!(main_res.as_style_ref().get_animation(), Some(AnimationPreset::None));

    let b_res = main_res.resolve_pseudo_style(PseudoElement::Before, &sctx).unwrap();
    assert_eq!(b_res.as_style_ref().bg(), Some(palette::SKY_400));
    assert_eq!(b_res.as_style_ref().resolved_margin(), [0.0, 0.0, 0.0, 8.0]);

    let a_res = main_res.resolve_pseudo_style(PseudoElement::After, &sctx).unwrap();
    assert_eq!(a_res.as_style_ref().text_color(), Some(palette::WHITE));

    let ph_res = main_res.resolve_pseudo_style(PseudoElement::Placeholder, &sctx).unwrap();
    assert_eq!(ph_res.as_style_ref().text_color(), Some(palette::ZINC_500));

    let mk_res = main_res.resolve_pseudo_style(PseudoElement::Marker, &sctx).unwrap();
    assert_eq!(mk_res.as_style_ref().text_color(), Some(palette::EMERALD_400));
}
