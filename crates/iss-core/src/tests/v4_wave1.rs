//! Wave 1 Tailwind CSS v4 parity unit tests:
//! 1. Official Tailwind CSS v4 OKLCH-derived palette constants
//! 2. Tailwind v4 `currentColor` defaults and wired `current`/`inherit` keyword slots
//! 3. Canonical Tailwind v4 shorthand-before-longhand cascade order
//! 4. Mixed physical + logical RTL resolution
//! 5. Quick v4 parser fixes (`z-<int>`, `rounded-[50%]`, `text-[length:14px]` / `em` / `pt`)

use crate::{
    palette, parse_classes, resolve_border_radius_for_size, BgColorKeyword, BorderColorKeyword,
    IssColor, IssDirection, IssOffset, OutlineStyle, ViewportResolveCtx, ZIndex,
};

#[test]
fn wave1_official_tailwind_v4_palette_values() {
    // Core vibrant 500 stops from Tailwind CSS v4 OKLCH theme.css
    assert_eq!(palette::RED_500, IssColor::hex(0xfb2c36));
    assert_eq!(palette::ORANGE_500, IssColor::hex(0xff6900));
    assert_eq!(palette::AMBER_500, IssColor::hex(0xfd9a00));
    assert_eq!(palette::YELLOW_500, IssColor::hex(0xefb100));
    assert_eq!(palette::GREEN_500, IssColor::hex(0x00c951));
    assert_eq!(palette::EMERALD_500, IssColor::hex(0x00bc7d));
    assert_eq!(palette::BLUE_500, IssColor::hex(0x2b7fff));
    assert_eq!(palette::PINK_500, IssColor::hex(0xf6339a));
    assert_eq!(palette::ROSE_500, IssColor::hex(0xff2056));

    // Neutral scales updated to v4 OKLCH
    assert_eq!(palette::SLATE_500, IssColor::hex(0x62748e));
    assert_eq!(palette::GRAY_500, IssColor::hex(0x6a7282));
    assert_eq!(palette::ZINC_500, IssColor::hex(0x71717b));
    assert_eq!(palette::NEUTRAL_500, IssColor::hex(0x737373));
    assert_eq!(palette::STONE_500, IssColor::hex(0x79716b));

    let s = parse_classes("bg-red-500 text-blue-500 border-emerald-500").unwrap();
    let sr = s.as_style_ref();
    assert_eq!(sr.bg(), Some(IssColor::hex(0xfb2c36)));
    assert_eq!(sr.text_color(), Some(IssColor::hex(0x2b7fff)));
    assert_eq!(sr.border_color(), Some(IssColor::hex(0x00bc7d)));
}

#[test]
fn wave1_current_color_defaults_and_keywords() {
    // Bare border defaults to currentColor (`text-red-500`)
    let b = parse_classes("text-red-500 border-2").unwrap();
    let bc_def = b.compute_default().surface.border_colors;
    assert_eq!(
        [bc_def.top, bc_def.right, bc_def.bottom, bc_def.left],
        [palette::RED_500; 4]
    );
    assert!(b.to_inline_css().contains("border-color: currentColor"));

    // Bare ring defaults to currentColor
    let r = parse_classes("text-emerald-500 ring-2").unwrap();
    assert_eq!(r.as_style_ref().resolved_ring_color(), palette::EMERALD_500);
    assert!(r.to_inline_css().contains("0 0 0 2px currentColor"));

    // Bare divide defaults to currentColor
    let d = parse_classes("text-blue-500 divide-y-2").unwrap();
    assert_eq!(d.compute_default().surface.divide_color, palette::BLUE_500);

    // Explicit `bg-current` resolves to text color
    let bgc = parse_classes("text-pink-500 bg-current").unwrap();
    assert_eq!(bgc.as_style_ref().bg_color_keyword(), Some(BgColorKeyword::Current));
    assert_eq!(bgc.as_style_ref().resolved_bg(None), Some(palette::PINK_500));

    // Per-side `border-t-current` overrides base border color with text color
    let side = parse_classes("text-rose-500 border-2 border-zinc-900 border-t-current").unwrap();
    let side_c = side.compute_default().surface.border_colors;
    assert_eq!(
        [side_c.top, side_c.right, side_c.bottom, side_c.left],
        [
            palette::ROSE_500,
            palette::ZINC_900,
            palette::ZINC_900,
            palette::ZINC_900,
        ]
    );

    // `outline-solid` default width is 3.0px (CSS medium) and color is currentColor
    let ol = parse_classes("text-orange-500 outline-solid").unwrap();
    assert_eq!(
        ol.as_style_ref().resolved_outline(),
        Some(crate::values::ResolvedOutline {
            width_px: 3.0,
            style: OutlineStyle::Solid,
            color: palette::ORANGE_500,
            offset_px: 0.0,
        })
    );

    // `hover:bg-current`, `hover:border-current`, `hover:ring-current` resolve to currentColor under hover
    let hv = parse_classes(
        "text-green-500 bg-zinc-900 border-2 border-zinc-700 ring-2 ring-zinc-700 \
         hover:bg-current hover:border-current hover:ring-current",
    )
    .unwrap();
    let hv_resolved = hv.resolve_with_states(800.0, false, crate::VariantKey::HOVER);
    let hvr = hv_resolved.as_style_ref();
    assert_eq!(hvr.bg_color_keyword(), Some(BgColorKeyword::Current));
    assert_eq!(hvr.border_color_keyword(), Some(BorderColorKeyword::Current));
    assert_eq!(hvr.get_ring_color_keyword(), Some(BorderColorKeyword::Current));
    assert_eq!(hvr.resolved_bg(None), Some(palette::GREEN_500));
    assert_eq!(hvr.resolved_border_color(None), Some(palette::GREEN_500));
    assert_eq!(hvr.resolved_ring_color(), palette::GREEN_500);

    // Gradient stop keywords (`from-current`, `via-current`, `to-current`)
    let gr = parse_classes("text-cyan-400 bg-linear-to-r from-current via-current to-current").unwrap();
    let gr_layers = gr.compute_default().surface.background_layers;
    assert_eq!(gr_layers.len(), 1);
    match &gr_layers.iter().next().unwrap().source {
        crate::values::PaintImage::Gradient(g) => {
            assert_eq!(g.stops.len(), 3);
            for stop in g.stops.iter() {
                assert_eq!(stop.color, palette::CYAN_400);
            }
        }
        other => panic!("expected gradient, got {other:?}"),
    }
}

#[test]
fn wave1_canonical_shorthand_before_longhand_cascade() {
    // Padding: px-2 p-4 keeps px=8px & py=16px
    let p1 = parse_classes("px-2 p-4").unwrap();
    assert_eq!(p1.as_style_ref().resolved_padding(), [16.0, 8.0, 16.0, 8.0]);

    // Padding 3-tier: pt-1 py-2 p-4 keeps pt=4px, pb=8px, px=16px
    let p2 = parse_classes("pt-1 py-2 p-4").unwrap();
    assert_eq!(p2.as_style_ref().resolved_padding(), [4.0, 16.0, 8.0, 16.0]);

    // Border radius: rounded-tl-none rounded-lg keeps tl=0
    let r1 = parse_classes("rounded-tl-none rounded-lg").unwrap();
    assert_eq!(r1.as_style_ref().authored_border_radius().as_authored_raw(), [0.0, 8.0, 8.0, 8.0]);

    // Border radius 3-tier: rounded-tl-none rounded-t-xl rounded-lg
    let r2 = parse_classes("rounded-tl-none rounded-t-xl rounded-lg").unwrap();
    assert_eq!(r2.as_style_ref().authored_border_radius().as_authored_raw(), [0.0, 12.0, 8.0, 8.0]);

    // Border width: border-t-0 border-2 keeps top=0
    let b1 = parse_classes("border-t-0 border-2").unwrap();
    assert_eq!(b1.as_style_ref().effective_border_widths(), [0.0, 2.0, 2.0, 2.0]);

    // Border color: border-t-red-500 border-blue-500 keeps top=red
    let bc = parse_classes("border-2 border-t-red-500 border-blue-500").unwrap();
    let bcs = bc.compute_default().surface.border_colors;
    assert_eq!(
        [bcs.top, bcs.right, bcs.bottom, bcs.left],
        [palette::RED_500, palette::BLUE_500, palette::BLUE_500, palette::BLUE_500]
    );

    // Margin: mx-auto m-4 keeps mx=auto & my=16px
    let m1 = parse_classes("mx-auto m-4").unwrap();
    assert_eq!(m1.as_style_ref().resolved_margin(), [16.0, 0.0, 16.0, 0.0]);
    assert_eq!(m1.as_style_ref().margin_auto_mask(), 0b1010);

    // Gap: gap-x-2 gap-4 keeps gap-x=8px & gap-y=16px
    let g1 = parse_classes("gap-x-2 gap-4").unwrap();
    assert_eq!(g1.as_style_ref().gap_x(), Some(8.0));
    assert_eq!(g1.as_style_ref().gap_y(), Some(16.0));

    // Inset: inset-x-2 inset-4 keeps left/right=8px & top/bottom=16px
    let i1 = parse_classes("inset-x-2 inset-4").unwrap();
    assert_eq!(i1.as_style_ref().pos_top(), Some(IssOffset::Px(16.0)));
    assert_eq!(i1.as_style_ref().pos_bottom(), Some(IssOffset::Px(16.0)));
    assert_eq!(i1.as_style_ref().pos_left(), Some(IssOffset::Px(8.0)));
    assert_eq!(i1.as_style_ref().pos_right(), Some(IssOffset::Px(8.0)));

    // Same-specificity tokens still resolve last-wins
    assert_eq!(parse_classes("p-2 p-4").unwrap().as_style_ref().resolved_padding(), [16.0; 4]);
    assert_eq!(parse_classes("px-2 px-6").unwrap().as_style_ref().resolved_padding(), [0.0, 24.0, 0.0, 24.0]);
    assert_eq!(parse_classes("pt-1 pt-3").unwrap().as_style_ref().resolved_padding(), [12.0, 0.0, 0.0, 0.0]);

    // Important still overrides non-important regardless of tier
    let imp = parse_classes("p-2! px-4").unwrap();
    assert_eq!(imp.as_style_ref().resolved_padding(), [8.0; 4]);
}

#[test]
fn wave1_mixed_physical_and_logical_rtl_resolution() {
    let rtl_ctx = ViewportResolveCtx {
        direction: IssDirection::Rtl,
        ..ViewportResolveCtx::default()
    };

    // Padding: `ps-4 pr-2` in RTL must NOT move physical `pr-2` onto the left edge!
    let p_mix = parse_classes("ps-4 pr-2").unwrap().resolve_viewport(&rtl_ctx);
    assert_eq!(p_mix.as_style_ref().resolved_padding(), [0.0, 8.0, 0.0, 0.0]);

    // `pr-2 ps-4` in RTL: both target the right edge at PADDING_SIDE; `ps-4` declared later wins (16px),
    // and neither leaks onto the left edge.
    let p_mix_rev = parse_classes("pr-2 ps-4").unwrap().resolve_viewport(&rtl_ctx);
    assert_eq!(p_mix_rev.as_style_ref().resolved_padding(), [0.0, 16.0, 0.0, 0.0]);

    let p_end_left = parse_classes("pe-4 pl-2").unwrap().resolve_viewport(&rtl_ctx);
    assert_eq!(p_end_left.as_style_ref().resolved_padding(), [0.0, 0.0, 0.0, 8.0]);

    // Shorthand + logical still preserves shorthand on opposite side in RTL
    let p_short = parse_classes("p-4 ps-8").unwrap().resolve_viewport(&rtl_ctx);
    assert_eq!(p_short.as_style_ref().resolved_padding(), [16.0, 32.0, 16.0, 16.0]);

    // Both logical still swap in RTL
    let p_both = parse_classes("ps-4 pe-2").unwrap().resolve_viewport(&rtl_ctx);
    assert_eq!(p_both.as_style_ref().resolved_padding(), [0.0, 16.0, 0.0, 8.0]);

    // Margin: `ms-4 mr-2` in RTL
    let m_mix = parse_classes("ms-4 mr-2").unwrap().resolve_viewport(&rtl_ctx);
    assert_eq!(m_mix.as_style_ref().resolved_margin(), [0.0, 8.0, 0.0, 0.0]);

    // Inset: `start-4 right-2` in RTL
    let in_mix = parse_classes("start-4 right-2").unwrap().resolve_viewport(&rtl_ctx);
    assert_eq!(in_mix.as_style_ref().pos_left(), None);
    assert_eq!(in_mix.as_style_ref().pos_right(), Some(IssOffset::Px(8.0)));

    // Border width: `border-s-2 border-r-4` in RTL
    let bw_mix = parse_classes("border-s-2 border-r-4").unwrap().resolve_viewport(&rtl_ctx);
    assert_eq!(bw_mix.as_style_ref().effective_border_widths(), [0.0, 4.0, 0.0, 0.0]);

    // Border radius: `rounded-ss-lg rounded-tr-none` & `rounded-ss-lg rounded-tr-xl` in RTL
    let br_none = parse_classes("rounded-ss-lg rounded-tr-none").unwrap().resolve_viewport(&rtl_ctx);
    assert_eq!(br_none.as_style_ref().authored_border_radius().as_authored_raw(), [0.0, 0.0, 0.0, 0.0]);

    let br_xl = parse_classes("rounded-ss-lg rounded-tr-xl").unwrap().resolve_viewport(&rtl_ctx);
    assert_eq!(br_xl.as_style_ref().authored_border_radius().as_authored_raw(), [0.0, 12.0, 0.0, 0.0]);

    // Scroll margin & scroll padding: `scroll-ms-4 scroll-mr-2`, `scroll-ps-4 scroll-pr-2` in RTL
    let sm_mix = parse_classes("scroll-ms-4 scroll-mr-2").unwrap().resolve_viewport(&rtl_ctx);
    let sm = sm_mix.as_style_ref().scroll_margin();
    assert_eq!(sm.left, None);
    assert_eq!(sm.right, Some(crate::IssLength::Px(8.0)));

    let sp_mix = parse_classes("scroll-ps-4 scroll-pr-2").unwrap().resolve_viewport(&rtl_ctx);
    let sp = sp_mix.as_style_ref().scroll_padding();
    assert_eq!(sp.left, None);
    assert_eq!(sp.right, Some(crate::IssLength::Px(8.0)));
}

#[test]
fn wave1_quick_parser_fixes_z_index_percent_radius_font_size() {
    // Arbitrary integer z-index (positive and negative)
    assert_eq!(parse_classes("z-1").unwrap().as_style_ref().z_index(), Some(ZIndex::Value(1)));
    assert_eq!(parse_classes("z-2").unwrap().as_style_ref().z_index(), Some(ZIndex::Value(2)));
    assert_eq!(parse_classes("z-100").unwrap().as_style_ref().z_index(), Some(ZIndex::Value(100)));
    assert_eq!(parse_classes("-z-10").unwrap().as_style_ref().z_index(), Some(ZIndex::Value(-10)));
    assert_eq!(parse_classes("-z-1").unwrap().as_style_ref().z_index(), Some(ZIndex::Value(-1)));
    assert_eq!(parse_classes("z-auto").unwrap().as_style_ref().z_index(), Some(ZIndex::Auto));

    // Percentage border radii (`rounded-[50%]`, `rounded-tl-[25%]`)
    let pct = parse_classes("rounded-[50%]").unwrap();
    assert!(pct.as_style_ref().has_border_radius());
    assert!(pct.as_style_ref().has_percent_border_radius());
    assert_eq!(
        resolve_border_radius_for_size(pct.as_style_ref().authored_border_radius(), 80.0, 40.0).to_array(),
        [20.0; 4]
    );
    assert!(pct.to_inline_css().contains("border-radius: 50%"));

    let pct_tl = parse_classes("rounded-tl-[25%]").unwrap();
    assert_eq!(
        resolve_border_radius_for_size(pct_tl.as_style_ref().authored_border_radius(), 100.0, 60.0).to_array(),
        [15.0, 0.0, 0.0, 0.0]
    );

    // `text-[length:14px]`, `em`, `pt` in `parse_font_size`
    assert_eq!(parse_classes("text-[length:14px]").unwrap().as_style_ref().font_size(), Some(14.0));
    assert_eq!(parse_classes("text-[length:1.5rem]").unwrap().as_style_ref().font_size(), Some(24.0));
    assert_eq!(parse_classes("text-[2em]").unwrap().as_style_ref().font_size(), Some(32.0));
    assert_eq!(parse_classes("text-[12pt]").unwrap().as_style_ref().font_size(), Some(16.0));
    let with_lh = parse_classes("text-[length:12pt]/6").unwrap();
    assert_eq!(with_lh.as_style_ref().font_size(), Some(16.0));
    assert_eq!(with_lh.as_style_ref().resolved_line_height(), Some(crate::LineHeight::Absolute(24.0)));
}
