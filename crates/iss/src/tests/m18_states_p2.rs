//! Milestone 18 Iced runtime tests: pseudo-elements (`before:`, `after:`, `placeholder:`,
//! `marker:`, `selection:`, `first-line:`, `first-letter:`), form/ARIA/data states on
//! `IssNodeState`, scoped `dir_rtl`/`dir_ltr` logical flipping, and `IssViewport` media prefs.

use iced::widget::Space;
use iced::Element;

use crate::{
    box_tw, box_tw_state, col_tw, dir_ltr, dir_rtl, input_tw, list_item_tw, list_tw, palette,
    row_tw, text_tw, text_tw_state, tw, with_direction, with_media_prefs, AnimationPreset,
    FlexDirection, IntoIss, IssContrast, IssDirection, IssNodeState, IssViewport, TextAlign,
};

#[test]
fn milestone18_viewport_rtl_and_media_preferences() {
    let vp_ltr = IssViewport::with_size(640.0, 360.0);
    let vp_rtl = IssViewport::with_size(360.0, 640.0)
        .rtl()
        .with_reduced_motion(true)
        .with_contrast(IssContrast::More);

    let s = tw!(
        "ps-6 pe-2 rounded-s-xl border-s-4 border-zinc-700 flex-row text-start \
         animate-pulse motion-reduce:animate-none contrast-more:border-2 \
         rtl:bg-indigo-700 ltr:bg-zinc-800 portrait:text-amber-300 landscape:text-sky-300"
    );

    let ltr_r = vp_ltr.resolve(s);
    assert_eq!(ltr_r.resolved_padding(), [0.0, 8.0, 0.0, 24.0]);
    assert_eq!(ltr_r.bg(), Some(palette::ZINC_800));
    assert_eq!(ltr_r.text_color(), Some(palette::SKY_300));
    assert_eq!(ltr_r.animation(), Some(AnimationPreset::Pulse));
    assert_eq!(ltr_r.flex_direction(), Some(FlexDirection::Row));

    let rtl_r = vp_rtl.resolve(s);
    assert_eq!(rtl_r.resolved_padding(), [0.0, 24.0, 0.0, 8.0]);
    assert_eq!(rtl_r.resolved_border_radius(), [0.0, 12.0, 12.0, 0.0]);
    assert_eq!(rtl_r.resolved_border_widths(), [2.0, 2.0, 2.0, 2.0]);
    assert_eq!(rtl_r.bg(), Some(palette::INDIGO_700));
    assert_eq!(rtl_r.text_color(), Some(palette::AMBER_300));
    assert_eq!(rtl_r.animation(), Some(AnimationPreset::None));
    assert_eq!(rtl_r.flex_direction(), Some(FlexDirection::RowReverse));
    assert_eq!(rtl_r.text_align(), Some(TextAlign::Right));

    let rtl_plain = IssViewport::new(640.0).rtl().resolve(tw!("border-s-4 border-s-sky-500"));
    assert_eq!(rtl_plain.resolved_border_widths(), [0.0, 4.0, 0.0, 0.0]);
}

#[test]
fn milestone18_node_state_aria_data_and_scoped_direction_media() {
    let st = IssNodeState::new()
        .aria_expanded()
        .with_aria("sort", "ascending")
        .with_data("state", "open")
        .with_data_flag("active")
        .required()
        .invalid();

    assert_eq!(st.attrs().len(), 4);
    assert!(!st.is_empty());

    let styled = tw!(
        "bg-zinc-900 border border-zinc-700 aria-expanded:bg-sky-700 \
         aria-[sort=ascending]:border-emerald-400 data-[state=open]:text-white \
         data-[active]:rounded-xl invalid:border-rose-500"
    )
    .into_iss()
    .into_owned();

    let (ctx, desc, direct) = crate::selector_ctx::snapshot_current_selector_env(
        st.flags(),
        st.attrs(),
        iss_core::NodeStateFlags::NONE,
        &[],
        false,
    );
    let eff = crate::selector_ctx::resolve_cascaded_style(&styled, &ctx, &desc, &direct);
    assert_eq!(eff.as_style_ref().bg(), Some(palette::SKY_700));
    assert_eq!(eff.as_style_ref().border_color(), Some(palette::ROSE_500));
    assert_eq!(eff.as_style_ref().text_color(), Some(palette::WHITE));

    // Scoped direction & media helpers
    let rtl_eff = with_direction(IssDirection::Rtl, || {
        let s = tw!("ps-5 pe-1 rtl:bg-sky-600 ltr:bg-zinc-800")
            .into_iss()
            .into_owned();
        let (c, d, dr) = crate::selector_ctx::snapshot_current_selector_env(
            iss_core::NodeStateFlags::NONE,
            &[],
            iss_core::NodeStateFlags::NONE,
            &[],
            false,
        );
        crate::selector_ctx::resolve_cascaded_style(&s, &c, &d, &dr)
    });
    assert_eq!(rtl_eff.as_style_ref().bg(), Some(palette::SKY_600));
    assert_eq!(rtl_eff.as_style_ref().resolved_padding(), [0.0, 20.0, 0.0, 4.0]);

    let vp = IssViewport::with_size(320.0, 640.0).with_contrast(IssContrast::More);
    let media_eff = with_media_prefs(&vp, || {
        let s = tw!("border border-zinc-700 contrast-more:border-2 portrait:bg-violet-700")
            .into_iss()
            .into_owned();
        let (c, d, dr) = crate::selector_ctx::snapshot_current_selector_env(
            iss_core::NodeStateFlags::NONE,
            &[],
            iss_core::NodeStateFlags::NONE,
            &[],
            false,
        );
        crate::selector_ctx::resolve_cascaded_style(&s, &c, &d, &dr)
    });
    assert_eq!(media_eff.as_style_ref().bg(), Some(palette::VIOLET_700));
    assert_eq!(media_eff.as_style_ref().uniform_border_width(), Some(2.0));
}

#[test]
fn milestone18_pseudo_element_widgets_and_dir_scope_construct_cleanly() {
    let _pseudo_card: Element<'_, ()> = box_tw(
        text_tw("Release Notes", tw!("text-sm font-semibold text-white")),
        tw!("relative pl-4 pr-3 py-2 bg-zinc-900 rounded-xl before:content-[''] before:absolute before:inset-y-0 before:left-0 before:w-1 before:bg-sky-500 after:content-['NEW'] after:text-xs after:text-emerald-400 after:ml-2"),
    );

    let _dropcap: Element<'_, ()> = text_tw(
        "Tailwind CSS v4 pseudo-elements render cleanly on Iced.",
        tw!("text-sm text-zinc-200 first-line:uppercase first-line:tracking-widest first-letter:text-5xl first-letter:font-bold first-letter:mr-3 first-letter:float-left"),
    )
    .into();

    let _input: Element<'_, ()> = input_tw(
        "Enter email...",
        "",
        tw!("w-full px-3 py-2 bg-zinc-950 border border-zinc-700 rounded-lg text-sm text-white placeholder:text-zinc-500 placeholder:italic selection:bg-sky-500"),
    )
    .on_input(|_| ())
    .into();

    let _list: Element<'_, ()> = list_tw(
        [
            list_item_tw("First item", tw!("text-xs text-zinc-200")),
            list_item_tw("Second item", tw!("text-xs text-zinc-200")),
        ],
        tw!("list-disc pl-5 gap-1 marker:text-sky-400"),
    );

    let _rtl_tree: Element<'_, ()> = dir_rtl(col_tw(
        [
            dir_ltr(box_tw(Space::new(16, 16), tw!("ps-4 bg-zinc-800"))),
            row_tw(
                [
                    box_tw_state(
                        text_tw_state(
                            "Item",
                            tw!("text-xs text-start rtl:text-amber-300"),
                            IssNodeState::new().with_data("active", "true"),
                        ),
                        tw!("ps-6 pe-2 border-s-4 border-s-sky-500 rounded-s-lg bg-zinc-900"),
                        IssNodeState::new().aria_selected(),
                    ),
                ],
                tw!("flex-row gap-2"),
            ),
        ],
        tw!("gap-2"),
    ));
}
