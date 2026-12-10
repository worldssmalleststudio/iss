//! Codegen helpers emitting `.rodata` `HotStyle`, cold slabs, variants, and `CompiledStyle` statics.

use iss_core::*;
use proc_macro::{Delimiter, Group, TokenStream, TokenTree};
use super::emit_op::emit_op;

pub(super) fn emit_f32(v: f32) -> String {
    if v.is_finite() {
        format!("{v:?}")
    } else {
        String::from("0.0_f32")
    }
}

fn emit_opt_f32(v: OptF32) -> String {
    if v.is_none() {
        String::from("_i::OptF32::NONE")
    } else {
        format!("_i::OptF32::from_raw({:#x})", v.to_raw())
    }
}

fn emit_opt_f32_arr4(arr: [OptF32; 4]) -> String {
    if arr[0] == arr[1] && arr[1] == arr[2] && arr[2] == arr[3] {
        format!("[{}; 4]", emit_opt_f32(arr[0]))
    } else {
        format!(
            "[{}, {}, {}, {}]",
            emit_opt_f32(arr[0]),
            emit_opt_f32(arr[1]),
            emit_opt_f32(arr[2]),
            emit_opt_f32(arr[3]),
        )
    }
}

fn emit_opt_f32_arr2(arr: [OptF32; 2]) -> String {
    if arr[0] == arr[1] {
        format!("[{}; 2]", emit_opt_f32(arr[0]))
    } else {
        format!("[{}, {}]", emit_opt_f32(arr[0]), emit_opt_f32(arr[1]))
    }
}

pub(super) fn emit_color(c: IssColor) -> String {
    format!("_i::IssColor::rgba({},{},{},{})", c.r, c.g, c.b, c.a)
}

pub(super) fn emit_length(len: IssLength) -> String {
    match len {
        IssLength::Px(px) => format!("_i::IssLength::Px({})", emit_f32(px)),
        IssLength::Full => String::from("_i::IssLength::Full"),
        IssLength::Auto => String::from("_i::IssLength::Auto"),
        IssLength::Fraction(n, d) => format!("_i::IssLength::Fraction({n},{d})"),
        IssLength::Percent(p) => format!("_i::IssLength::Percent({})", emit_f32(p)),
        IssLength::MinContent => String::from("_i::IssLength::MinContent"),
        IssLength::MaxContent => String::from("_i::IssLength::MaxContent"),
        IssLength::FitContent => String::from("_i::IssLength::FitContent"),
        IssLength::Screen => String::from("_i::IssLength::Screen"),
        IssLength::Svw => String::from("_i::IssLength::Svw"),
        IssLength::Lvw => String::from("_i::IssLength::Lvw"),
        IssLength::Dvw => String::from("_i::IssLength::Dvw"),
        IssLength::Svh => String::from("_i::IssLength::Svh"),
        IssLength::Lvh => String::from("_i::IssLength::Lvh"),
        IssLength::Dvh => String::from("_i::IssLength::Dvh"),
        IssLength::Ch(c) => format!("_i::IssLength::Ch({})", emit_f32(c)),
        IssLength::CalcLinear(p, x) => format!("_i::IssLength::CalcLinear({p},{x})"),
    }
}

pub(super) fn emit_font_weight(fw: FontWeight) -> String {
    match fw {
        FontWeight::Custom(w) => format!("_i::FontWeight::Custom({w})"),
        other => format!("_i::FontWeight::{other:?}"),
    }
}

pub(super) fn emit_font_stretch(fs: FontStretch) -> String {
    match fs {
        FontStretch::Percent(p) => format!("_i::FontStretch::Percent({p})"),
        other => format!("_i::FontStretch::{other:?}"),
    }
}

pub(super) fn emit_letter_spacing(ls: LetterSpacing) -> String {
    match ls {
        LetterSpacing::Em(e) => format!("_i::LetterSpacing::Em({})", emit_f32(e)),
        LetterSpacing::Px(px) => format!("_i::LetterSpacing::Px({})", emit_f32(px)),
    }
}

pub(super) fn emit_line_clamp(lc: LineClamp) -> String {
    match lc {
        LineClamp::None => String::from("_i::LineClamp::None"),
        LineClamp::Lines(n) => format!("_i::LineClamp::Lines({n})"),
    }
}

pub(super) fn emit_decoration_color(dc: DecorationColor) -> String {
    match dc {
        DecorationColor::Color(c) => format!("_i::DecorationColor::Color({})", emit_color(c)),
        DecorationColor::Inherit => String::from("_i::DecorationColor::Inherit"),
        DecorationColor::Current => String::from("_i::DecorationColor::Current"),
    }
}

pub(super) fn emit_decoration_thickness(dt: TextDecorationThickness) -> String {
    match dt {
        TextDecorationThickness::Auto => String::from("_i::TextDecorationThickness::Auto"),
        TextDecorationThickness::FromFont => String::from("_i::TextDecorationThickness::FromFont"),
        TextDecorationThickness::Px(px) => {
            format!("_i::TextDecorationThickness::Px({})", emit_f32(px))
        }
    }
}

pub(super) fn emit_underline_offset(uo: TextUnderlineOffset) -> String {
    match uo {
        TextUnderlineOffset::Auto => String::from("_i::TextUnderlineOffset::Auto"),
        TextUnderlineOffset::Px(px) => format!("_i::TextUnderlineOffset::Px({})", emit_f32(px)),
    }
}

pub(super) fn emit_vertical_align(va: VerticalAlign) -> String {
    match va {
        VerticalAlign::Px(px) => format!("_i::VerticalAlign::Px({})", emit_f32(px)),
        other => format!("_i::VerticalAlign::{other:?}"),
    }
}

pub(super) fn emit_offset(o: IssOffset) -> String {
    match o {
        IssOffset::Px(px) => format!("_i::IssOffset::Px({})", emit_f32(px)),
        IssOffset::Fraction(n, d) => format!("_i::IssOffset::Fraction({n},{d})"),
        IssOffset::Auto => String::from("_i::IssOffset::Auto"),
    }
}

pub(super) fn emit_z_index(z: ZIndex) -> String {
    match z {
        ZIndex::Auto => String::from("_i::ZIndex::Auto"),
        ZIndex::Value(v) => format!("_i::ZIndex::Value({v})"),
    }
}

pub(super) fn emit_aspect_ratio(ar: AspectRatio) -> String {
    match ar {
        AspectRatio::Auto => String::from("_i::AspectRatio::Auto"),
        AspectRatio::Ratio(w, h) => {
            format!("_i::AspectRatio::Ratio({},{})", emit_f32(w), emit_f32(h))
        }
    }
}

pub(super) fn emit_columns(c: Columns) -> String {
    match c {
        Columns::Auto => String::from("_i::Columns::Auto"),
        Columns::Count(n) => format!("_i::Columns::Count({n})"),
        Columns::Width(px) => format!("_i::Columns::Width({})", emit_f32(px)),
    }
}

pub(super) fn emit_grid_line(l: GridLine) -> String {
    match l {
        GridLine::Auto => String::from("_i::GridLine::Auto"),
        GridLine::Line(n) => format!("_i::GridLine::Line({n})"),
        GridLine::Span(n) => format!("_i::GridLine::Span({n})"),
    }
}

fn emit_grid_track_bound(b: GridTrackBound) -> String {
    match b {
        GridTrackBound::Auto => String::from("_i::GridTrackBound::Auto"),
        GridTrackBound::MinContent => String::from("_i::GridTrackBound::MinContent"),
        GridTrackBound::MaxContent => String::from("_i::GridTrackBound::MaxContent"),
        GridTrackBound::Px(v) => format!("_i::GridTrackBound::Px({})", emit_f32(v)),
        GridTrackBound::Percent(p) => format!("_i::GridTrackBound::Percent({})", emit_f32(p)),
        GridTrackBound::Fr(f) => format!("_i::GridTrackBound::Fr({})", emit_f32(f)),
    }
}

pub(super) fn emit_grid_track(t: GridTrack) -> String {
    match t {
        GridTrack::Auto => String::from("_i::GridTrack::Auto"),
        GridTrack::MinContent => String::from("_i::GridTrack::MinContent"),
        GridTrack::MaxContent => String::from("_i::GridTrack::MaxContent"),
        GridTrack::Px(v) => format!("_i::GridTrack::Px({})", emit_f32(v)),
        GridTrack::Percent(p) => format!("_i::GridTrack::Percent({})", emit_f32(p)),
        GridTrack::Fr(f) => format!("_i::GridTrack::Fr({})", emit_f32(f)),
        GridTrack::MinMax(a, b) => format!(
            "_i::GridTrack::MinMax({},{})",
            emit_grid_track_bound(a),
            emit_grid_track_bound(b)
        ),
    }
}

pub(super) fn emit_compact_track(t: CompactGridTrack) -> String {
    format!(
        "_i::CompactGridTrack{{tag_a:{},tag_b:{},val_a:{},val_b:{}}}",
        t.tag_a,
        t.tag_b,
        emit_f32(t.val_a),
        emit_f32(t.val_b)
    )
}

pub(super) fn emit_grid_template(tpl: GridTemplate) -> String {
    match tpl {
        GridTemplate::None => String::from("_i::GridTemplate::None"),
        GridTemplate::Subgrid => String::from("_i::GridTemplate::Subgrid"),
        GridTemplate::RepeatEqual(n) => format!("_i::GridTemplate::RepeatEqual({n})"),
        GridTemplate::Tracks { .. } => {
            let items: Vec<String> = (0..tpl.track_count())
                .filter_map(|i| tpl.track_at(i))
                .map(emit_grid_track)
                .collect();
            format!("_i::GridTemplate::from_tracks(&[{}])", items.join(","))
        }
    }
}

pub(super) fn emit_line_height(lh: LineHeight) -> String {
    match lh {
        LineHeight::Relative(r) => format!("_i::LineHeight::Relative({})", emit_f32(r)),
        LineHeight::Absolute(px) => format!("_i::LineHeight::Absolute({})", emit_f32(px)),
    }
}

fn emit_hot(hot: &HotStyle) -> String {
    let mut fields: Vec<String> = Vec::new();
    if hot.pad != [OptF32::NONE; 4] {
        fields.push(format!("pad:{}", emit_opt_f32_arr4(hot.pad)));
    }
    if hot.margin != [OptF32::NONE; 4] {
        fields.push(format!("margin:{}", emit_opt_f32_arr4(hot.margin)));
    }
    if hot.gap != [OptF32::NONE; 2] {
        fields.push(format!("gap:{}", emit_opt_f32_arr2(hot.gap)));
    }
    if let Some(w) = hot.width {
        fields.push(format!("width: ::core::option::Option::Some({})", emit_length(w)));
    }
    if let Some(h) = hot.height {
        fields.push(format!("height: ::core::option::Option::Some({})", emit_length(h)));
    }
    if hot.border_width != [OptF32::NONE; 4] {
        fields.push(format!("border_width:{}", emit_opt_f32_arr4(hot.border_width)));
    }
    if hot.border_radius != [OptF32::NONE; 4] {
        fields.push(format!("border_radius:{}", emit_opt_f32_arr4(hot.border_radius)));
    }
    if hot.flags.has_bg() {
        fields.push(format!("bg:{}", emit_color(hot.bg)));
    }
    if hot.flags.has_border_color() {
        fields.push(format!("border_color:{}", emit_color(hot.border_color)));
    }
    if hot.flags.has_text_color() {
        fields.push(format!("text_color:{}", emit_color(hot.text_color)));
    }
    if hot.font_size.is_some() {
        fields.push(format!("font_size:{}", emit_opt_f32(hot.font_size)));
    }
    if hot.line_height.is_some() {
        fields.push(format!("line_height:{}", emit_opt_f32(hot.line_height)));
    }
    if hot.opacity.is_some() {
        fields.push(format!("opacity:{}", emit_opt_f32(hot.opacity)));
    }
    if !hot.flags.is_empty() {
        fields.push(format!(
            "flags:_i::StyleFlags::from_raw({},{},{})",
            hot.flags.w0, hot.flags.w1, hot.flags.w2
        ));
    }
    if !hot.features.is_none() {
        fields.push(format!("features:_i::FeatureFlags({})", hot.features.0));
    }

    if fields.is_empty() {
        String::from("_i::HotStyle::EMPTY")
    } else {
        format!("_i::HotStyle{{{},.._i::HotStyle::EMPTY}}", fields.join(","))
    }
}

fn emit_cold_typo(t: &ColdTypography) -> String {
    let mut f: Vec<String> = Vec::new();
    if let Some(v) = t.font_weight_custom { f.push(format!("font_weight_custom: ::core::option::Option::Some({v})")); }
    if let Some(v) = t.font_smoothing { f.push(format!("font_smoothing: ::core::option::Option::Some(_i::FontSmoothing::{v:?})")); }
    if let Some(v) = t.font_stretch { f.push(format!("font_stretch: ::core::option::Option::Some({})", emit_font_stretch(v))); }
    if !t.font_variant_numeric.is_empty() { f.push(format!("font_variant_numeric:_i::FontVariantNumeric({})", t.font_variant_numeric.0)); }
    if let Some(v) = t.letter_spacing { f.push(format!("letter_spacing: ::core::option::Option::Some({})", emit_letter_spacing(v))); }
    if let Some(v) = t.line_clamp { f.push(format!("line_clamp: ::core::option::Option::Some({})", emit_line_clamp(v))); }
    if let Some(v) = t.list_style_type { f.push(format!("list_style_type: ::core::option::Option::Some(_i::ListStyleType::{v:?})")); }
    if let Some(v) = t.list_style_position { f.push(format!("list_style_position: ::core::option::Option::Some(_i::ListStylePosition::{v:?})")); }
    if let Some(v) = t.list_style_image { f.push(format!("list_style_image: ::core::option::Option::Some(_i::ListStyleImage::{v:?})")); }
    if let Some(v) = t.text_color_keyword { f.push(format!("text_color_keyword: ::core::option::Option::Some(_i::TextColorKeyword::{v:?})")); }
    if !t.decoration_line.is_empty() { f.push(format!("decoration_line:_i::TextDecorationLine({})", t.decoration_line.0)); }
    if let Some(v) = t.decoration_color { f.push(format!("decoration_color: ::core::option::Option::Some({})", emit_decoration_color(v))); }
    if let Some(v) = t.decoration_style { f.push(format!("decoration_style: ::core::option::Option::Some(_i::TextDecorationStyle::{v:?})")); }
    if let Some(v) = t.decoration_thickness { f.push(format!("decoration_thickness: ::core::option::Option::Some({})", emit_decoration_thickness(v))); }
    if let Some(v) = t.underline_offset { f.push(format!("underline_offset: ::core::option::Option::Some({})", emit_underline_offset(v))); }
    if let Some(v) = t.text_transform { f.push(format!("text_transform: ::core::option::Option::Some(_i::TextTransform::{v:?})")); }
    if let Some(v) = t.text_overflow { f.push(format!("text_overflow: ::core::option::Option::Some(_i::TextOverflow::{v:?})")); }
    if let Some(v) = t.text_wrap { f.push(format!("text_wrap: ::core::option::Option::Some(_i::TextWrap::{v:?})")); }
    if t.text_indent.is_some() { f.push(format!("text_indent:{}", emit_opt_f32(t.text_indent))); }
    if let Some(v) = t.tab_size { f.push(format!("tab_size: ::core::option::Option::Some({v})")); }
    if let Some(v) = t.vertical_align { f.push(format!("vertical_align: ::core::option::Option::Some({})", emit_vertical_align(v))); }
    if let Some(v) = t.word_break { f.push(format!("word_break: ::core::option::Option::Some(_i::WordBreak::{v:?})")); }
    if let Some(v) = t.overflow_wrap { f.push(format!("overflow_wrap: ::core::option::Option::Some(_i::OverflowWrap::{v:?})")); }
    if let Some(v) = t.hyphens { f.push(format!("hyphens: ::core::option::Option::Some(_i::Hyphens::{v:?})")); }
    if let Some(v) = t.content { f.push(format!("content: ::core::option::Option::Some(_i::ContentValue::{v:?})")); }

    if f.is_empty() {
        String::from("_i::ColdTypography::EMPTY")
    } else {
        format!("_i::ColdTypography{{{},.._i::ColdTypography::EMPTY}}", f.join(","))
    }
}

fn emit_cold_text_strings(s: &ColdTextStrings) -> String {
    let mut entries: Vec<String> = Vec::new();
    for slot in TextStrSlot::ALL {
        if let Some(val) = s.get(slot) {
            entries.push(format!("(_i::TextStrSlot::{slot:?},{val:?})"));
        }
    }
    if entries.is_empty() {
        String::from("_i::ColdTextStrings::EMPTY")
    } else {
        format!("_i::ColdTextStrings::Static(&[{}])", entries.join(","))
    }
}

pub(super) fn emit_compact_shadow(s: CompactShadow) -> String {
    format!(
        "_i::CompactShadow{{dx_q:{},dy_q:{},blur_q:{},spread_q:{},color:{}}}",
        s.dx_q,
        s.dy_q,
        s.blur_q,
        s.spread_q,
        emit_color(s.color)
    )
}

pub(super) fn emit_shadow_color(c: ShadowColor) -> String {
    match c {
        ShadowColor::Color(col) => format!("_i::ShadowColor::Color({})", emit_color(col)),
        ShadowColor::Inherit => String::from("_i::ShadowColor::Inherit"),
        ShadowColor::Current => String::from("_i::ShadowColor::Current"),
        ShadowColor::Initial => String::from("_i::ShadowColor::Initial"),
    }
}

fn emit_cold_effects(e: &ColdEffects) -> String {
    let mut f: Vec<String> = Vec::new();
    if e.packed_meta != [0, 0] {
        f.push(format!("packed_meta:[{},{}]", e.packed_meta[0], e.packed_meta[1]));
    }
    if e.outer_shadow_custom != CompactShadow::ZERO {
        f.push(format!("outer_shadow_custom:{}", emit_compact_shadow(e.outer_shadow_custom)));
    }
    if e.inset_shadow_custom != CompactShadow::ZERO {
        f.push(format!("inset_shadow_custom:{}", emit_compact_shadow(e.inset_shadow_custom)));
    }
    if e.text_shadow_custom != CompactShadow::ZERO {
        f.push(format!("text_shadow_custom:{}", emit_compact_shadow(e.text_shadow_custom)));
    }
    if e.mask_stop_pos != ColdEffects::EMPTY_STOP_POS {
        let items: Vec<String> = e
            .mask_stop_pos
            .iter()
            .map(|p| format!("[{},{}]", p[0], p[1]))
            .collect();
        f.push(format!("mask_stop_pos:[{}]", items.join(",")));
    }
    if e.inset_ring_width_q != ColdEffects::WIDTH_UNSET {
        f.push(format!("inset_ring_width_q:{}", e.inset_ring_width_q));
    }
    if e.shadow_flags != 0 { f.push(format!("shadow_flags:{}", e.shadow_flags)); }
    if e.shadow_alpha_q != ColdEffects::ALPHA_UNSET { f.push(format!("shadow_alpha_q:{}", e.shadow_alpha_q)); }
    if e.inset_shadow_alpha_q != ColdEffects::ALPHA_UNSET { f.push(format!("inset_shadow_alpha_q:{}", e.inset_shadow_alpha_q)); }
    if e.text_shadow_alpha_q != ColdEffects::ALPHA_UNSET { f.push(format!("text_shadow_alpha_q:{}", e.text_shadow_alpha_q)); }
    if e.mask_flags != 0 { f.push(format!("mask_flags:{}", e.mask_flags)); }
    if e.mask_stop_units != 0 { f.push(format!("mask_stop_units:{}", e.mask_stop_units)); }
    if e.mask_stop_color_set != 0 { f.push(format!("mask_stop_color_set:{}", e.mask_stop_color_set)); }
    if e.mask_linear_angle_q != ColdEffects::ANGLE_UNSET { f.push(format!("mask_linear_angle_q:{}", e.mask_linear_angle_q)); }
    if e.mask_conic_angle_q != ColdEffects::ANGLE_UNSET { f.push(format!("mask_conic_angle_q:{}", e.mask_conic_angle_q)); }
    if e.mask_pos_x_q != 0 { f.push(format!("mask_pos_x_q:{}", e.mask_pos_x_q)); }
    if e.mask_pos_y_q != 0 { f.push(format!("mask_pos_y_q:{}", e.mask_pos_y_q)); }
    if e.mask_size_x_q != 0 { f.push(format!("mask_size_x_q:{}", e.mask_size_x_q)); }
    if e.mask_size_y_q != 0 { f.push(format!("mask_size_y_q:{}", e.mask_size_y_q)); }
    if e.mask_radial_at_x_q != 0 { f.push(format!("mask_radial_at_x_q:{}", e.mask_radial_at_x_q)); }
    if e.mask_radial_at_y_q != 0 { f.push(format!("mask_radial_at_y_q:{}", e.mask_radial_at_y_q)); }
    if e.shadow_color_raw != IssColor::TRANSPARENT {
        f.push(format!("shadow_color_raw:{}", emit_color(e.shadow_color_raw)));
    }
    if e.inset_shadow_color_raw != IssColor::TRANSPARENT {
        f.push(format!("inset_shadow_color_raw:{}", emit_color(e.inset_shadow_color_raw)));
    }
    if e.inset_ring_color_raw != IssColor::TRANSPARENT {
        f.push(format!("inset_ring_color_raw:{}", emit_color(e.inset_ring_color_raw)));
    }
    if e.text_shadow_color_raw != IssColor::TRANSPARENT {
        f.push(format!("text_shadow_color_raw:{}", emit_color(e.text_shadow_color_raw)));
    }
    if e.mask_from_color != IssColor::BLACK {
        f.push(format!("mask_from_color:{}", emit_color(e.mask_from_color)));
    }
    if e.mask_to_color != IssColor::TRANSPARENT {
        f.push(format!("mask_to_color:{}", emit_color(e.mask_to_color)));
    }
    if f.is_empty() {
        String::from("_i::ColdEffects::EMPTY")
    } else {
        format!("_i::ColdEffects{{{},.._i::ColdEffects::EMPTY}}", f.join(","))
    }
}

fn emit_cold_filters(fi: &ColdFilters) -> String {
    let mut f: Vec<String> = Vec::new();
    if fi.filter_flags != 0 { f.push(format!("filter_flags:{}", fi.filter_flags)); }
    if fi.backdrop_flags != 0 { f.push(format!("backdrop_flags:{}", fi.backdrop_flags)); }
    if fi.drop_shadow_custom != CompactShadow::ZERO {
        f.push(format!("drop_shadow_custom:{}", emit_compact_shadow(fi.drop_shadow_custom)));
    }
    if fi.drop_shadow_color_raw != IssColor::TRANSPARENT {
        f.push(format!("drop_shadow_color_raw:{}", emit_color(fi.drop_shadow_color_raw)));
    }
    if fi.drop_shadow_alpha_q != ColdFilters::ALPHA_UNSET {
        f.push(format!("drop_shadow_alpha_q:{}", fi.drop_shadow_alpha_q));
    }
    if fi.blur_q != 0 { f.push(format!("blur_q:{}", fi.blur_q)); }
    if fi.brightness_q != 1000 { f.push(format!("brightness_q:{}", fi.brightness_q)); }
    if fi.contrast_q != 1000 { f.push(format!("contrast_q:{}", fi.contrast_q)); }
    if fi.grayscale_q != 0 { f.push(format!("grayscale_q:{}", fi.grayscale_q)); }
    if fi.hue_rotate_q != 0 { f.push(format!("hue_rotate_q:{}", fi.hue_rotate_q)); }
    if fi.invert_q != 0 { f.push(format!("invert_q:{}", fi.invert_q)); }
    if fi.saturate_q != 1000 { f.push(format!("saturate_q:{}", fi.saturate_q)); }
    if fi.sepia_q != 0 { f.push(format!("sepia_q:{}", fi.sepia_q)); }
    if fi.backdrop_blur_q != 0 { f.push(format!("backdrop_blur_q:{}", fi.backdrop_blur_q)); }
    if fi.backdrop_brightness_q != 1000 { f.push(format!("backdrop_brightness_q:{}", fi.backdrop_brightness_q)); }
    if fi.backdrop_contrast_q != 1000 { f.push(format!("backdrop_contrast_q:{}", fi.backdrop_contrast_q)); }
    if fi.backdrop_grayscale_q != 0 { f.push(format!("backdrop_grayscale_q:{}", fi.backdrop_grayscale_q)); }
    if fi.backdrop_hue_rotate_q != 0 { f.push(format!("backdrop_hue_rotate_q:{}", fi.backdrop_hue_rotate_q)); }
    if fi.backdrop_invert_q != 0 { f.push(format!("backdrop_invert_q:{}", fi.backdrop_invert_q)); }
    if fi.backdrop_opacity_q != 1000 { f.push(format!("backdrop_opacity_q:{}", fi.backdrop_opacity_q)); }
    if fi.backdrop_saturate_q != 1000 { f.push(format!("backdrop_saturate_q:{}", fi.backdrop_saturate_q)); }
    if fi.backdrop_sepia_q != 0 { f.push(format!("backdrop_sepia_q:{}", fi.backdrop_sepia_q)); }
    if f.is_empty() {
        String::from("_i::ColdFilters::EMPTY")
    } else {
        format!("_i::ColdFilters{{{},.._i::ColdFilters::EMPTY}}", f.join(","))
    }
}

fn emit_cold_transforms(tr: &ColdTransforms) -> String {
    let mut f: Vec<String> = Vec::new();
    if tr.flags != 0 { f.push(format!("flags:{}", tr.flags)); }
    if tr.flags2 != 0 { f.push(format!("flags2:{}", tr.flags2)); }
    if tr.translate_x != 0.0 { f.push(format!("translate_x:{}", emit_f32(tr.translate_x))); }
    if tr.translate_y != 0.0 { f.push(format!("translate_y:{}", emit_f32(tr.translate_y))); }
    if tr.translate_z != 0.0 { f.push(format!("translate_z:{}", emit_f32(tr.translate_z))); }
    if tr.origin_x != 50.0 { f.push(format!("origin_x:{}", emit_f32(tr.origin_x))); }
    if tr.origin_y != 50.0 { f.push(format!("origin_y:{}", emit_f32(tr.origin_y))); }
    if tr.persp_origin_x != 50.0 { f.push(format!("persp_origin_x:{}", emit_f32(tr.persp_origin_x))); }
    if tr.persp_origin_y != 50.0 { f.push(format!("persp_origin_y:{}", emit_f32(tr.persp_origin_y))); }
    if tr.rotate_q != 0 { f.push(format!("rotate_q:{}", tr.rotate_q)); }
    if tr.rotate_x_q != 0 { f.push(format!("rotate_x_q:{}", tr.rotate_x_q)); }
    if tr.rotate_y_q != 0 { f.push(format!("rotate_y_q:{}", tr.rotate_y_q)); }
    if tr.rotate_z_q != 0 { f.push(format!("rotate_z_q:{}", tr.rotate_z_q)); }
    if tr.scale_x_q != 1000 { f.push(format!("scale_x_q:{}", tr.scale_x_q)); }
    if tr.scale_y_q != 1000 { f.push(format!("scale_y_q:{}", tr.scale_y_q)); }
    if tr.scale_z_q != 1000 { f.push(format!("scale_z_q:{}", tr.scale_z_q)); }
    if tr.skew_x_q != 0 { f.push(format!("skew_x_q:{}", tr.skew_x_q)); }
    if tr.skew_y_q != 0 { f.push(format!("skew_y_q:{}", tr.skew_y_q)); }
    if tr.origin_z_q != 0 { f.push(format!("origin_z_q:{}", tr.origin_z_q)); }
    if tr.perspective_q != 0 { f.push(format!("perspective_q:{}", tr.perspective_q)); }
    if tr.border_spacing_x_q != 0 { f.push(format!("border_spacing_x_q:{}", tr.border_spacing_x_q)); }
    if tr.border_spacing_y_q != 0 { f.push(format!("border_spacing_y_q:{}", tr.border_spacing_y_q)); }
    if tr.zoom_q != 1000 { f.push(format!("zoom_q:{}", tr.zoom_q)); }
    if f.is_empty() {
        String::from("_i::ColdTransforms::EMPTY")
    } else {
        format!("_i::ColdTransforms{{{},.._i::ColdTransforms::EMPTY}}", f.join(","))
    }
}

pub(super) fn emit_svg_paint(p: SvgPaint) -> String {
    match p {
        SvgPaint::None => String::from("_i::SvgPaint::None"),
        SvgPaint::Inherit => String::from("_i::SvgPaint::Inherit"),
        SvgPaint::Current => String::from("_i::SvgPaint::Current"),
        SvgPaint::Color(c) => format!("_i::SvgPaint::Color({})", emit_color(c)),
    }
}

pub(super) fn emit_accent_color(v: AccentColor) -> String {
    match v {
        AccentColor::Auto => String::from("_i::AccentColor::Auto"),
        AccentColor::Inherit => String::from("_i::AccentColor::Inherit"),
        AccentColor::Current => String::from("_i::AccentColor::Current"),
        AccentColor::Color(c) => format!("_i::AccentColor::Color({})", emit_color(c)),
        AccentColor::Custom => String::from("_i::AccentColor::Custom"),
    }
}

pub(super) fn emit_caret_color(v: CaretColor) -> String {
    match v {
        CaretColor::Auto => String::from("_i::CaretColor::Auto"),
        CaretColor::Inherit => String::from("_i::CaretColor::Inherit"),
        CaretColor::Current => String::from("_i::CaretColor::Current"),
        CaretColor::Color(c) => format!("_i::CaretColor::Color({})", emit_color(c)),
        CaretColor::Custom => String::from("_i::CaretColor::Custom"),
    }
}

pub(super) fn emit_scrollbar_color_part(v: ScrollbarColorPart) -> String {
    match v {
        ScrollbarColorPart::Auto => String::from("_i::ScrollbarColorPart::Auto"),
        ScrollbarColorPart::Inherit => String::from("_i::ScrollbarColorPart::Inherit"),
        ScrollbarColorPart::Current => String::from("_i::ScrollbarColorPart::Current"),
        ScrollbarColorPart::Color(c) => format!("_i::ScrollbarColorPart::Color({})", emit_color(c)),
        ScrollbarColorPart::Custom => String::from("_i::ScrollbarColorPart::Custom"),
    }
}

fn emit_cold_interactivity(ia: &ColdInteractivity) -> String {
    let mut f: Vec<String> = Vec::new();
    if ia.flags != 0 {
        f.push(format!("flags:{:#x}", ia.flags));
    }
    if ia.accent_color != IssColor::TRANSPARENT {
        f.push(format!("accent_color:{}", emit_color(ia.accent_color)));
    }
    if ia.caret_color != IssColor::TRANSPARENT {
        f.push(format!("caret_color:{}", emit_color(ia.caret_color)));
    }
    if ia.scrollbar_thumb != IssColor::TRANSPARENT {
        f.push(format!("scrollbar_thumb:{}", emit_color(ia.scrollbar_thumb)));
    }
    if ia.scrollbar_track != IssColor::TRANSPARENT {
        f.push(format!("scrollbar_track:{}", emit_color(ia.scrollbar_track)));
    }
    if ia.scroll_margin_q != [ColdInteractivity::SCROLL_Q_NONE; 4] {
        f.push(format!("scroll_margin_q:{:?}", ia.scroll_margin_q));
    }
    if ia.scroll_padding_q != [ColdInteractivity::SCROLL_Q_NONE; 4] {
        f.push(format!("scroll_padding_q:{:?}", ia.scroll_padding_q));
    }
    if f.is_empty() {
        String::from("_i::ColdInteractivity::EMPTY")
    } else if f.len() == 7 {
        format!("_i::ColdInteractivity{{{}}}", f.join(","))
    } else {
        format!("_i::ColdInteractivity{{{},.._i::ColdInteractivity::EMPTY}}", f.join(","))
    }
}

fn emit_cold_motion(m: &ColdMotionSvg) -> String {
    let mut f: Vec<String> = Vec::new();
    if m.flags != 0 { f.push(format!("flags:{}", m.flags)); }
    if m.duration_ms != 0.0 { f.push(format!("duration_ms:{}", emit_f32(m.duration_ms))); }
    if m.delay_ms != 0.0 { f.push(format!("delay_ms:{}", emit_f32(m.delay_ms))); }
    if m.bezier != [0.0; 4] {
        f.push(format!(
            "bezier:[{},{},{},{}]",
            emit_f32(m.bezier[0]),
            emit_f32(m.bezier[1]),
            emit_f32(m.bezier[2]),
            emit_f32(m.bezier[3])
        ));
    }
    if m.fill_color != IssColor::TRANSPARENT {
        f.push(format!("fill_color:{}", emit_color(m.fill_color)));
    }
    if m.stroke_color != IssColor::TRANSPARENT {
        f.push(format!("stroke_color:{}", emit_color(m.stroke_color)));
    }
    if m.stroke_width != 0.0 { f.push(format!("stroke_width:{}", emit_f32(m.stroke_width))); }
    if f.is_empty() {
        String::from("_i::ColdMotionSvg::EMPTY")
    } else {
        format!("_i::ColdMotionSvg{{{},.._i::ColdMotionSvg::EMPTY}}", f.join(","))
    }
}

pub(super) fn emit_bg_coord(c: BgCoord) -> String {
    match c {
        BgCoord::Percent(p) => format!("_i::BgCoord::Percent({})", emit_f32(p)),
        BgCoord::Px(px) => format!("_i::BgCoord::Px({})", emit_f32(px)),
    }
}

pub(super) fn emit_bg_size_dim(d: BgSizeDim) -> String {
    match d {
        BgSizeDim::Auto => String::from("_i::BgSizeDim::Auto"),
        BgSizeDim::Percent(p) => format!("_i::BgSizeDim::Percent({})", emit_f32(p)),
        BgSizeDim::Px(px) => format!("_i::BgSizeDim::Px({})", emit_f32(px)),
    }
}

pub(super) fn emit_outline_color(c: OutlineColor) -> String {
    match c {
        OutlineColor::Color(col) => format!("_i::OutlineColor::Color({})", emit_color(col)),
        OutlineColor::Inherit => String::from("_i::OutlineColor::Inherit"),
        OutlineColor::Current => String::from("_i::OutlineColor::Current"),
    }
}

fn emit_cold_bg(b: &ColdBackground) -> String {
    let mut f: Vec<String> = Vec::new();
    if b.pos_x_val.is_some() { f.push(format!("pos_x_val:{}", emit_opt_f32(b.pos_x_val))); }
    if b.pos_y_val.is_some() { f.push(format!("pos_y_val:{}", emit_opt_f32(b.pos_y_val))); }
    if b.size_x_val.is_some() { f.push(format!("size_x_val:{}", emit_opt_f32(b.size_x_val))); }
    if b.size_y_val.is_some() { f.push(format!("size_y_val:{}", emit_opt_f32(b.size_y_val))); }
    if b.angle_deg.is_some() { f.push(format!("angle_deg:{}", emit_opt_f32(b.angle_deg))); }
    if b.grad_at_x_val.is_some() { f.push(format!("grad_at_x_val:{}", emit_opt_f32(b.grad_at_x_val))); }
    if b.grad_at_y_val.is_some() { f.push(format!("grad_at_y_val:{}", emit_opt_f32(b.grad_at_y_val))); }
    if b.from_pos.is_some() { f.push(format!("from_pos:{}", emit_opt_f32(b.from_pos))); }
    if b.via_pos.is_some() { f.push(format!("via_pos:{}", emit_opt_f32(b.via_pos))); }
    if b.to_pos.is_some() { f.push(format!("to_pos:{}", emit_opt_f32(b.to_pos))); }
    if b.from_color().is_some() { f.push(format!("from_color_raw:{}", emit_color(b.from_color_raw))); }
    if b.via_color().is_some() { f.push(format!("via_color_raw:{}", emit_color(b.via_color_raw))); }
    if b.to_color().is_some() { f.push(format!("to_color_raw:{}", emit_color(b.to_color_raw))); }
    if let Some(v) = b.attachment { f.push(format!("attachment: ::core::option::Option::Some(_i::BgAttachment::{v:?})")); }
    if let Some(v) = b.clip { f.push(format!("clip: ::core::option::Option::Some(_i::BgClip::{v:?})")); }
    if let Some(v) = b.origin { f.push(format!("origin: ::core::option::Option::Some(_i::BgOrigin::{v:?})")); }
    if let Some(v) = b.color_keyword { f.push(format!("color_keyword: ::core::option::Option::Some(_i::BgColorKeyword::{v:?})")); }
    if let Some(v) = b.repeat { f.push(format!("repeat: ::core::option::Option::Some(_i::BgRepeat::{v:?})")); }
    if let Some(v) = b.image_kind { f.push(format!("image_kind: ::core::option::Option::Some(_i::BgImageKind::{v:?})")); }
    if let Some(v) = b.linear_dir { f.push(format!("linear_dir: ::core::option::Option::Some(_i::GradientDirection::{v:?})")); }
    if let Some(v) = b.radial_shape { f.push(format!("radial_shape: ::core::option::Option::Some(_i::RadialShape::{v:?})")); }
    if let Some(v) = b.radial_extent { f.push(format!("radial_extent: ::core::option::Option::Some(_i::RadialExtent::{v:?})")); }
    if let Some(v) = b.interp { f.push(format!("interp: ::core::option::Option::Some(_i::GradientInterp::{v:?})")); }
    if b.coord_units != 0 { f.push(format!("coord_units:{}", b.coord_units)); }
    if b.size_meta != 0 { f.push(format!("size_meta:{}", b.size_meta)); }
    if b.color_mask != 0 { f.push(format!("color_mask:{}", b.color_mask)); }
    if b.stop_keywords != 0 { f.push(format!("stop_keywords:{}", b.stop_keywords)); }
    if f.is_empty() {
        String::from("_i::ColdBackground::EMPTY")
    } else {
        format!("_i::ColdBackground{{{},.._i::ColdBackground::EMPTY}}", f.join(","))
    }
}

fn emit_cold_border(b: &ColdBorderOutline) -> String {
    let mut f: Vec<String> = Vec::new();
    if b.has_per_side_colors() {
        let items: Vec<String> = b.side_colors_raw.iter().map(|c| emit_color(*c)).collect();
        f.push(format!("side_colors_raw:[{}]", items.join(",")));
        f.push(format!("side_color_meta:{}", b.side_color_meta));
    }
    if let Some(v) = b.border_color_keyword {
        f.push(format!("border_color_keyword: ::core::option::Option::Some(_i::BorderColorKeyword::{v:?})"));
    }
    if let Some(v) = b.border_style {
        f.push(format!("border_style: ::core::option::Option::Some(_i::BorderStyle::{v:?})"));
    }
    if let Some(v) = b.divide_style {
        f.push(format!("divide_style: ::core::option::Option::Some(_i::BorderStyle::{v:?})"));
    }
    if let Some(v) = b.divide_color_keyword {
        f.push(format!("divide_color_keyword: ::core::option::Option::Some(_i::BorderColorKeyword::{v:?})"));
    }
    if b.divide_x_reverse {
        f.push(String::from("divide_x_reverse:true"));
    }
    if b.divide_y_reverse {
        f.push(String::from("divide_y_reverse:true"));
    }
    if b.outline_width.is_some() {
        f.push(format!("outline_width:{}", emit_opt_f32(b.outline_width)));
    }
    if let Some(v) = b.outline_color {
        f.push(format!("outline_color: ::core::option::Option::Some({})", emit_outline_color(v)));
    }
    if let Some(v) = b.outline_style {
        f.push(format!("outline_style: ::core::option::Option::Some(_i::OutlineStyle::{v:?})"));
    }
    if b.outline_offset.is_some() {
        f.push(format!("outline_offset:{}", emit_opt_f32(b.outline_offset)));
    }
    if f.is_empty() {
        String::from("_i::ColdBorderOutline::EMPTY")
    } else {
        format!(
            "_i::ColdBorderOutline{{{},.._i::ColdBorderOutline::EMPTY}}",
            f.join(",")
        )
    }
}

fn emit_cold_grid(g: &ColdGrid) -> String {
    let mut f: Vec<String> = Vec::new();
    if let Some(v) = g.grid_template_columns {
        f.push(format!("grid_template_columns: ::core::option::Option::Some({})", emit_grid_template(v)));
    }
    if let Some(v) = g.grid_template_rows {
        f.push(format!("grid_template_rows: ::core::option::Option::Some({})", emit_grid_template(v)));
    }
    if (g.flags & ColdGrid::HAS_AUTO_COLS) != 0 {
        f.push(format!("grid_auto_columns_raw:{}", emit_compact_track(g.grid_auto_columns_raw)));
    }
    if (g.flags & ColdGrid::HAS_AUTO_ROWS) != 0 {
        f.push(format!("grid_auto_rows_raw:{}", emit_compact_track(g.grid_auto_rows_raw)));
    }
    if let Some(v) = g.grid_col_start {
        f.push(format!("grid_col_start: ::core::option::Option::Some({})", emit_grid_line(v)));
    }
    if let Some(v) = g.grid_col_end {
        f.push(format!("grid_col_end: ::core::option::Option::Some({})", emit_grid_line(v)));
    }
    if let Some(v) = g.grid_row_start {
        f.push(format!("grid_row_start: ::core::option::Option::Some({})", emit_grid_line(v)));
    }
    if let Some(v) = g.grid_row_end {
        f.push(format!("grid_row_end: ::core::option::Option::Some({})", emit_grid_line(v)));
    }
    if let Some(v) = g.grid_auto_flow {
        f.push(format!("grid_auto_flow: ::core::option::Option::Some(_i::GridAutoFlow::{v:?})"));
    }
    if g.flags != 0 {
        f.push(format!("flags:{}", g.flags));
    }
    if f.is_empty() {
        String::from("_i::ColdGrid::EMPTY")
    } else if f.len() == 10 {
        format!("_i::ColdGrid{{{}}}", f.join(","))
    } else {
        format!("_i::ColdGrid{{{},.._i::ColdGrid::EMPTY}}", f.join(","))
    }
}

fn emit_cold_layout_val(c: &ColdLayout) -> String {
    let mut f: Vec<String> = Vec::new();
    if let Some(v) = c.min_width { f.push(format!("min_width: ::core::option::Option::Some({})", emit_length(v))); }
    if let Some(v) = c.max_width { f.push(format!("max_width: ::core::option::Option::Some({})", emit_length(v))); }
    if let Some(v) = c.min_height { f.push(format!("min_height: ::core::option::Option::Some({})", emit_length(v))); }
    if let Some(v) = c.max_height { f.push(format!("max_height: ::core::option::Option::Some({})", emit_length(v))); }
    if let Some(v) = c.flex_basis { f.push(format!("flex_basis: ::core::option::Option::Some({})", emit_length(v))); }
    if let Some(v) = c.pos_top { f.push(format!("pos_top: ::core::option::Option::Some({})", emit_offset(v))); }
    if let Some(v) = c.pos_right { f.push(format!("pos_right: ::core::option::Option::Some({})", emit_offset(v))); }
    if let Some(v) = c.pos_bottom { f.push(format!("pos_bottom: ::core::option::Option::Some({})", emit_offset(v))); }
    if let Some(v) = c.pos_left { f.push(format!("pos_left: ::core::option::Option::Some({})", emit_offset(v))); }
    if c.space_x.is_some() { f.push(format!("space_x:{}", emit_opt_f32(c.space_x))); }
    if c.space_y.is_some() { f.push(format!("space_y:{}", emit_opt_f32(c.space_y))); }
    if c.flex_grow.is_some() { f.push(format!("flex_grow:{}", emit_opt_f32(c.flex_grow))); }
    if c.flex_shrink.is_some() { f.push(format!("flex_shrink:{}", emit_opt_f32(c.flex_shrink))); }
    if c.ring_width.is_some() { f.push(format!("ring_width:{}", emit_opt_f32(c.ring_width))); }
    if c.divide_x.is_some() { f.push(format!("divide_x:{}", emit_opt_f32(c.divide_x))); }
    if c.divide_y.is_some() { f.push(format!("divide_y:{}", emit_opt_f32(c.divide_y))); }
    if let Some(v) = c.aspect_ratio { f.push(format!("aspect_ratio: ::core::option::Option::Some({})", emit_aspect_ratio(v))); }
    if let Some(v) = c.columns { f.push(format!("columns: ::core::option::Option::Some({})", emit_columns(v))); }
    if c.flags != 0 { f.push(format!("flags:{:#x}", c.flags)); }
    if c.ring_color().is_some() { f.push(format!("ring_color_raw:{}", emit_color(c.ring_color_raw))); }
    if c.divide_color().is_some() { f.push(format!("divide_color_raw:{}", emit_color(c.divide_color_raw))); }
    if let Some(v) = c.z_index { f.push(format!("z_index: ::core::option::Option::Some({})", emit_z_index(v))); }
    if c.order().is_some() { f.push(format!("order_raw:{}", c.order_raw)); }

    if f.is_empty() {
        String::from("_i::ColdLayout::EMPTY")
    } else {
        format!("_i::ColdLayout{{{},.._i::ColdLayout::EMPTY}}", f.join(","))
    }
}

fn emit_cascade_key(k: CascadeKey) -> String {
    if k.merge_layer == 0 {
        format!(
            "_i::CascadeKey::raw({},{},{},{},{})",
            k.head, k.vp_rank, k.cq_rank, k.prop_order.0, k.source_order,
        )
    } else {
        format!(
            "_i::CascadeKey{{head:{},vp_rank:{},cq_rank:{},merge_layer:{},prop_order:_i::PropertyOrder({}),source_order:{}}}",
            k.head,
            k.vp_rank,
            k.cq_rank,
            k.merge_layer,
            k.prop_order.0,
            k.source_order,
        )
    }
}

fn emit_decls(decls: &[Decl]) -> String {
    if decls.is_empty() {
        return String::from("&[]");
    }
    let items: Vec<String> = decls
        .iter()
        .map(|d| {
            let ck = d.cascade;
            if d.theme_idx != 0 {
                format!(
                    "_i::Decl::theme_var(_i::VariantKey({}),{},{},{})",
                    d.key.0,
                    d.chain_idx,
                    d.theme_idx,
                    emit_cascade_key(ck),
                )
            } else if ck.merge_layer == 0 {
                let op_str = emit_op(d.op);
                let default_po = ck.prop_order == d.op.property_order();
                if d.key.0 == 0
                    && d.chain_idx == 0
                    && ck.head == 0
                    && ck.vp_rank == 0
                    && ck.cq_rank == 0
                {
                    if default_po {
                        format!("_i::Decl::base({op_str},{})", ck.source_order)
                    } else {
                        format!(
                            "_i::Decl::base_po({op_str},{},{})",
                            ck.prop_order.0, ck.source_order
                        )
                    }
                } else if default_po {
                    if d.chain_idx == 0 {
                        format!(
                            "_i::Decl::var({},{},{},{},{},{op_str})",
                            d.key.0, ck.head, ck.vp_rank, ck.cq_rank, ck.source_order
                        )
                    } else {
                        format!(
                            "_i::Decl::var_chain({},{},{},{},{},{},{op_str})",
                            d.key.0,
                            d.chain_idx,
                            ck.head,
                            ck.vp_rank,
                            ck.cq_rank,
                            ck.source_order
                        )
                    }
                } else {
                    format!(
                        "_i::Decl::concrete(_i::VariantKey({}),{},{},{op_str})",
                        d.key.0,
                        d.chain_idx,
                        emit_cascade_key(ck),
                    )
                }
            } else {
                format!(
                    "_i::Decl::concrete(_i::VariantKey({}),{},{},{})",
                    d.key.0,
                    d.chain_idx,
                    emit_cascade_key(ck),
                    emit_op(d.op),
                )
            }
        })
        .collect();
    format!("&[{}]", items.join(","))
}

fn emit_inline_str_n<const N: usize>(s: InlineStr<N>) -> String {
    if s.is_empty() {
        String::from("_i::InlineStr::EMPTY")
    } else {
        format!("_i::InlineStr::from_str({:?})", s.as_str())
    }
}

fn emit_inline_str24(s: InlineStr<24>) -> String {
    emit_inline_str_n(s)
}

fn emit_inline_str16(s: InlineStr<16>) -> String {
    emit_inline_str_n(s)
}

fn emit_an_plus_b(ab: AnPlusB) -> String {
    format!("_i::AnPlusB{{a:{},b:{}}}", ab.a, ab.b)
}

fn emit_selector_atom(atom: SelectorAtom) -> String {
    match atom {
        SelectorAtom::Structural(st) => format!("_i::SelectorAtom::Structural(_i::SimpleState::{st:?})"),
        SelectorAtom::NthChild(ab) => format!("_i::SelectorAtom::NthChild({})", emit_an_plus_b(ab)),
        SelectorAtom::NthLastChild(ab) => format!("_i::SelectorAtom::NthLastChild({})", emit_an_plus_b(ab)),
        SelectorAtom::NthOfType(ab) => format!("_i::SelectorAtom::NthOfType({})", emit_an_plus_b(ab)),
        SelectorAtom::NthLastOfType(ab) => format!("_i::SelectorAtom::NthLastOfType({})", emit_an_plus_b(ab)),
        SelectorAtom::Group { state, name } => format!(
            "_i::SelectorAtom::Group{{state:_i::SimpleState::{state:?},name:{}}}",
            emit_inline_str24(name)
        ),
        SelectorAtom::GroupHas { state, name } => format!(
            "_i::SelectorAtom::GroupHas{{state:_i::SimpleState::{state:?},name:{}}}",
            emit_inline_str24(name)
        ),
        SelectorAtom::GroupHasArbitrary { raw, name } => format!(
            "_i::SelectorAtom::GroupHasArbitrary{{raw:{},name:{}}}",
            emit_inline_str16(raw),
            emit_inline_str16(name)
        ),
        SelectorAtom::GroupNot { state, name } => format!(
            "_i::SelectorAtom::GroupNot{{state:_i::SimpleState::{state:?},name:{}}}",
            emit_inline_str24(name)
        ),
        SelectorAtom::Peer { state, name } => format!(
            "_i::SelectorAtom::Peer{{state:_i::SimpleState::{state:?},name:{}}}",
            emit_inline_str24(name)
        ),
        SelectorAtom::PeerHas { state, name } => format!(
            "_i::SelectorAtom::PeerHas{{state:_i::SimpleState::{state:?},name:{}}}",
            emit_inline_str24(name)
        ),
        SelectorAtom::PeerHasArbitrary { raw, name } => format!(
            "_i::SelectorAtom::PeerHasArbitrary{{raw:{},name:{}}}",
            emit_inline_str16(raw),
            emit_inline_str16(name)
        ),
        SelectorAtom::PeerNot { state, name } => format!(
            "_i::SelectorAtom::PeerNot{{state:_i::SimpleState::{state:?},name:{}}}",
            emit_inline_str24(name)
        ),
        SelectorAtom::DirectChild => String::from("_i::SelectorAtom::DirectChild"),
        SelectorAtom::AllDescendants => String::from("_i::SelectorAtom::AllDescendants"),
        SelectorAtom::SelfState(st) => format!("_i::SelectorAtom::SelfState(_i::SimpleState::{st:?})"),
        SelectorAtom::NotState(st) => format!("_i::SelectorAtom::NotState(_i::SimpleState::{st:?})"),
        SelectorAtom::NotGroup { state, name } => format!(
            "_i::SelectorAtom::NotGroup{{state:_i::SimpleState::{state:?},name:{}}}",
            emit_inline_str24(name)
        ),
        SelectorAtom::NotPeer { state, name } => format!(
            "_i::SelectorAtom::NotPeer{{state:_i::SimpleState::{state:?},name:{}}}",
            emit_inline_str24(name)
        ),
        SelectorAtom::NotIn(st) => format!("_i::SelectorAtom::NotIn(_i::SimpleState::{st:?})"),
        SelectorAtom::NotNthChild(ab) => format!("_i::SelectorAtom::NotNthChild({})", emit_an_plus_b(ab)),
        SelectorAtom::NotNthLastChild(ab) => format!("_i::SelectorAtom::NotNthLastChild({})", emit_an_plus_b(ab)),
        SelectorAtom::NotNthOfType(ab) => format!("_i::SelectorAtom::NotNthOfType({})", emit_an_plus_b(ab)),
        SelectorAtom::NotNthLastOfType(ab) => format!("_i::SelectorAtom::NotNthLastOfType({})", emit_an_plus_b(ab)),
        SelectorAtom::NotHas(st) => format!("_i::SelectorAtom::NotHas(_i::SimpleState::{st:?})"),
        SelectorAtom::NotArbitrary(raw) => format!("_i::SelectorAtom::NotArbitrary({})", emit_inline_str24(raw)),
        SelectorAtom::HasState(st) => format!("_i::SelectorAtom::HasState(_i::SimpleState::{st:?})"),
        SelectorAtom::HasArbitrary(raw) => format!("_i::SelectorAtom::HasArbitrary({})", emit_inline_str24(raw)),
        SelectorAtom::InState(st) => format!("_i::SelectorAtom::InState(_i::SimpleState::{st:?})"),
        SelectorAtom::InArbitrary(raw) => format!("_i::SelectorAtom::InArbitrary({})", emit_inline_str24(raw)),
        SelectorAtom::Pseudo(p) => format!("_i::SelectorAtom::Pseudo(_i::PseudoElement::{p:?})"),
        SelectorAtom::Attr { kind, target, expr } => format!(
            "_i::SelectorAtom::Attr{{kind:_i::AttrKind::{kind:?},target:_i::AttrTarget::{target:?},expr:{}}}",
            emit_inline_str_n(expr)
        ),
        SelectorAtom::NamedAttr { meta, buf } => {
            let (kind, target, expr, name) = SelectorAtom::named_attr_parts(meta, &buf);
            format!(
                "_i::SelectorAtom::named_attr(_i::AttrKind::{kind:?},_i::AttrTarget::{target:?},{expr:?},{name:?})"
            )
        }
        SelectorAtom::Media(m) => format!("_i::SelectorAtom::Media(_i::MediaPref::{m:?})"),
        SelectorAtom::ViewportMin(px_le) => format!("_i::SelectorAtom::ViewportMin({px_le:?})"),
        SelectorAtom::ViewportMax(px_le) => format!("_i::SelectorAtom::ViewportMax({px_le:?})"),
        SelectorAtom::ContainerMin { px_le, name } => format!(
            "_i::SelectorAtom::ContainerMin{{px_le:{px_le:?},name:{}}}",
            emit_inline_str24(name)
        ),
        SelectorAtom::ContainerMax { px_le, name } => format!(
            "_i::SelectorAtom::ContainerMax{{px_le:{px_le:?},name:{}}}",
            emit_inline_str24(name)
        ),
        SelectorAtom::Arbitrary(raw) => format!(
            "_i::SelectorAtom::Arbitrary({})",
            emit_inline_str_n(raw)
        ),
    }
}

fn emit_selector_chain(chain: SelectorChain) -> String {
    let atoms: Vec<String> = chain
        .atoms
        .iter()
        .map(|opt| match opt {
            Some(a) => format!("::core::option::Option::Some({})", emit_selector_atom(*a)),
            None => String::from("::core::option::Option::None"),
        })
        .collect();
    let pseudo = match chain.pseudo {
        Some(p) => format!("::core::option::Option::Some(_i::PseudoElement::{p:?})"),
        None => String::from("::core::option::Option::None"),
    };
    format!(
        "_i::SelectorChain{{atoms:[{}],len:{},pseudo: {}}}",
        atoms.join(","),
        chain.len,
        pseudo
    )
}

fn emit_selector_markers(m: &SelectorMarkers) -> String {
    if m.is_empty() {
        return String::from("_i::SelectorMarkers::EMPTY");
    }
    format!(
        "_i::SelectorMarkers{{is_group:{},is_peer:{},group_names:[{},{}],group_name_len:{},peer_names:[{},{}],peer_name_len:{},container_type:_i::ContainerType::{:?},container_name:{}}}",
        m.is_group,
        m.is_peer,
        emit_inline_str24(m.group_names[0]),
        emit_inline_str24(m.group_names[1]),
        m.group_name_len,
        emit_inline_str24(m.peer_names[0]),
        emit_inline_str24(m.peer_names[1]),
        m.peer_name_len,
        m.container_type,
        emit_inline_str24(m.container_name),
    )
}

fn emit_theme_var_payloads(vars: &[ThemeVarPayload]) -> String {
    if vars.is_empty() {
        return String::from("&[]");
    }
    let items: Vec<String> = vars
        .iter()
        .map(|b| {
            format!(
                "_i::ThemeVarPayload{{target:_i::ThemeVarTarget::{:?},mask:{},negate:{},alpha:{},var_hash:{}u32,var_name:_i::InlineStr::<40>::from_str({:?}),fallback:_i::InlineStr::<52>::from_str({:?})}}",
                b.target,
                b.mask,
                b.negate,
                emit_opt_f32(b.alpha),
                b.var_hash,
                b.var_name.as_str(),
                b.fallback.as_str(),
            )
        })
        .collect();
    format!("&[{}]", items.join(","))
}

fn emit_selector_chains(chains: &[SelectorChain]) -> String {
    if chains.is_empty() {
        return String::from("&[]");
    }
    let items: Vec<String> = chains.iter().map(|c| emit_selector_chain(*c)).collect();
    format!("&[{}]", items.join(","))
}

pub(super) fn emit_compiled_style_tokens(
    s: &IssStyle,
    root_tokens: &[TokenTree],
) -> TokenStream {
    let cold_opt = s.cold.as_ref().filter(|c| !c.is_empty());
    let grid_opt = s.cold.grid_ref().filter(|g| !g.is_empty());
    let bg_opt = s.cold.bg_ref().filter(|b| !b.is_empty());
    let border_opt = s.cold.border_ref().filter(|b| !b.is_empty());
    let effects_opt = s.cold.effects_ref().filter(|e| !e.is_empty());
    let filters_opt = s.cold.filters_ref().filter(|fi| !fi.is_empty());
    let transforms_opt = s.cold.transforms_ref().filter(|tr| !tr.is_empty());
    let motion_opt = s.cold.motion_ref().filter(|m| !m.is_empty());
    let interactivity_opt = s.cold.interactivity_ref().filter(|ia| !ia.is_empty());
    let typo_opt = s.typo.as_ref().filter(|t| !t.is_empty());
    let strs_opt = s.typo.strings_ref().filter(|st| !st.is_empty());
    let decls = s.decls.decls();
    let chains = s.decls.chains();
    let theme_vars = s.decls.theme_vars();
    let markers = s.decls.markers();
    let has_ext = !chains.is_empty() || !theme_vars.is_empty() || !markers.is_empty();
    if s.hot == HotStyle::EMPTY
        && cold_opt.is_none()
        && grid_opt.is_none()
        && bg_opt.is_none()
        && border_opt.is_none()
        && effects_opt.is_none()
        && filters_opt.is_none()
        && transforms_opt.is_none()
        && motion_opt.is_none()
        && interactivity_opt.is_none()
        && typo_opt.is_none()
        && strs_opt.is_none()
        && decls.is_empty()
        && !has_ext
    {
        let mut out = TokenStream::new();
        out.extend(root_tokens.iter().cloned());
        out.extend(
            "::__private_core::TwStyle::EMPTY"
                .parse::<TokenStream>()
                .expect("valid empty TwStyle tokens"),
        );
        return out;
    }

    let mut fields: Vec<String> = Vec::new();
    if s.hot != HotStyle::EMPTY {
        fields.push(format!("hot:{}", emit_hot(&s.hot)));
    }
    match (
        cold_opt,
        grid_opt,
        bg_opt,
        border_opt,
        effects_opt,
        filters_opt,
        transforms_opt,
        motion_opt,
        interactivity_opt,
    ) {
        (None, None, None, None, None, None, None, None, None) => {}
        (Some(c), None, None, None, None, None, None, None, None) => {
            fields.push(format!("cold:_i::StaticCold::Layout(&{})", emit_cold_layout_val(c)));
        }
        (None, Some(g), None, None, None, None, None, None, None) => {
            fields.push(format!("cold:_i::StaticCold::Grid(&{})", emit_cold_grid(g)));
        }
        (None, None, Some(b), None, None, None, None, None, None) => {
            fields.push(format!("cold:_i::StaticCold::Bg(&{})", emit_cold_bg(b)));
        }
        (None, None, None, Some(bo), None, None, None, None, None) => {
            fields.push(format!("cold:_i::StaticCold::Border(&{})", emit_cold_border(bo)));
        }
        (None, None, None, None, Some(e), None, None, None, None) => {
            fields.push(format!("cold:_i::StaticCold::Effects(&{})", emit_cold_effects(e)));
        }
        (None, None, None, None, None, Some(fi), None, None, None) => {
            fields.push(format!("cold:_i::StaticCold::Filters(&{})", emit_cold_filters(fi)));
        }
        (None, None, None, None, None, None, Some(tr), None, None) => {
            fields.push(format!("cold:_i::StaticCold::Transforms(&{})", emit_cold_transforms(tr)));
        }
        (None, None, None, None, None, None, None, Some(m), None) => {
            fields.push(format!("cold:_i::StaticCold::Motion(&{})", emit_cold_motion(m)));
        }
        (None, None, None, None, None, None, None, None, Some(ia)) => {
            fields.push(format!("cold:_i::StaticCold::Interactivity(&{})", emit_cold_interactivity(ia)));
        }
        (l, g, b, bo, e, fi, tr, m, ia) => {
            let mut full_fields: Vec<String> = Vec::new();
            let mut present: u16 = 0;
            if let Some(v) = l {
                present |= ColdFull::LAYOUT;
                full_fields.push(format!("layout:{}", emit_cold_layout_val(v)));
            }
            if let Some(v) = g {
                present |= ColdFull::GRID;
                full_fields.push(format!("grid:{}", emit_cold_grid(v)));
            }
            if let Some(v) = b {
                present |= ColdFull::BG;
                full_fields.push(format!("bg:{}", emit_cold_bg(v)));
            }
            if let Some(v) = bo {
                present |= ColdFull::BORDER;
                full_fields.push(format!("border:{}", emit_cold_border(v)));
            }
            if let Some(v) = e {
                present |= ColdFull::EFFECTS;
                full_fields.push(format!("effects:{}", emit_cold_effects(v)));
            }
            if let Some(v) = fi {
                present |= ColdFull::FILTERS;
                full_fields.push(format!("filters:{}", emit_cold_filters(v)));
            }
            if let Some(v) = tr {
                present |= ColdFull::TRANSFORMS;
                full_fields.push(format!("transforms:{}", emit_cold_transforms(v)));
            }
            if let Some(v) = m {
                present |= ColdFull::MOTION;
                full_fields.push(format!("motion:{}", emit_cold_motion(v)));
            }
            if let Some(v) = ia {
                present |= ColdFull::INTERACTIVITY;
                full_fields.push(format!("interactivity:{}", emit_cold_interactivity(v)));
            }
            full_fields.insert(0, format!("present:_i::ColdPresentMask({present})"));
            if full_fields.len() == 10 {
                fields.push(format!(
                    "cold:_i::StaticCold::Full(&_i::ColdFull{{{}}})",
                    full_fields.join(",")
                ));
            } else {
                fields.push(format!(
                    "cold:_i::StaticCold::Full(&_i::ColdFull{{{},.._i::ColdFull::EMPTY}})",
                    full_fields.join(",")
                ));
            }
        }
    }
    match (typo_opt, strs_opt) {
        (_, Some(st)) => {
            let t_expr = match typo_opt {
                Some(t) => emit_cold_typo(t),
                None => String::from("_i::ColdTypography::EMPTY"),
            };
            let s_expr = emit_cold_text_strings(st);
            fields.push(format!(
                "typo:_i::StaticTypo::WithStrings(&_i::ColdTypoWithStrings{{typo:{t_expr},strings:{s_expr}}})"
            ));
        }
        (Some(t), None) => {
            fields.push(format!("typo:_i::StaticTypo::Basic(&{})", emit_cold_typo(t)));
        }
        (None, None) => {}
    }
    if !decls.is_empty() {
        fields.push(format!("decls:{}", emit_decls(decls)));
    }
    if has_ext {
        let mut pseudo_mask: u16 = 0;
        let mut first_pseudo: usize = decls.len();
        let mut last_non_pseudo: usize = 0;
        for (idx, d) in decls.iter().enumerate() {
            let pseudo = if d.chain_idx != 0 {
                chains.get((d.chain_idx - 1) as usize).and_then(|c| c.pseudo)
            } else {
                None
            };
            if let Some(p) = pseudo {
                pseudo_mask |= 1u16 << (p as u8);
                if idx < first_pseudo {
                    first_pseudo = idx;
                }
            } else {
                last_non_pseudo = idx + 1;
            }
        }
        fields.push(format!(
            "ext: ::core::option::Option::Some(&_i::StaticDeclBundle{{chains:{},theme_vars:{},markers:{},pseudo_mask:{pseudo_mask},first_pseudo:{first_pseudo},last_non_pseudo:{last_non_pseudo}}})",
            emit_selector_chains(chains),
            emit_theme_var_payloads(theme_vars),
            emit_selector_markers(markers),
        ));
    }
    if !s.hot.features.is_none() {
        fields.push(format!("features:_i::FeatureFlags({})", s.hot.features.0));
    }
    let variant_key_union = s.variant_key_union();
    if variant_key_union != 0 {
        fields.push(format!("variant_key_union:{variant_key_union}"));
    }
    let decl_flags = s.decl_flags();
    if decl_flags != 0 {
        fields.push(format!("decl_flags:{decl_flags}"));
    }

    let body = if fields.len() == 8 {
        format!("_i::CompiledStyle{{{}}}", fields.join(","))
    } else {
        format!("_i::CompiledStyle{{{},.._i::CompiledStyle::EMPTY}}", fields.join(","))
    };
    let mut inner = TokenStream::new();
    inner.extend(
        "use "
            .parse::<TokenStream>()
            .expect("valid use keyword"),
    );
    inner.extend(root_tokens.iter().cloned());
    inner.extend(
        format!("::__private_core as _i;const S:_i::CompiledStyle={body};_i::TwStyle(&S)")
            .parse::<TokenStream>()
            .expect("generated TwStyle tokens must be valid Rust"),
    );
    TokenStream::from(TokenTree::Group(Group::new(Delimiter::Brace, inner)))
}
