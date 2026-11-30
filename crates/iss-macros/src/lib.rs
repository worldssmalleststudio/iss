//! Zero-dependency compile-time `tw!("...")` procedural macro for ISS.
//!
//! Pre-folds the entire base Tailwind cascade at compile time, emits a minimal `.rodata`
//! [`iss_core::CompiledStyle`] containing ONLY non-default fields and sparse [`iss_core::VariantEntry`]
//! ops, and evaluates to an 8-byte `Copy` [`iss_core::TwStyle`] handle.

use proc_macro::{TokenStream, TokenTree};

use iss_core::{
    parse_classes, AccentColor, AspectRatio, BgCoord, BgSizeDim, CaretColor, ColdBackground,
    ColdBorderOutline, ColdEffects, ColdFilters, ColdGrid, ColdInteractivity, ColdLayout,
    ColdMotionSvg, ColdTextStrings, ColdTransforms, ColdTypography, Columns, CompactGridTrack,
    CompactShadow, DecorationColor, FontStretch, FontWeight, GridLine, GridTemplate, GridTrack,
    GridTrackBound, HotStyle, IssColor, IssLength, IssOffset, IssStyle, LetterSpacing, LineClamp,
    LineHeight, OptF32, OutlineColor, ScrollbarColorPart, ShadowColor, StyleOp, SvgPaint,
    TextDecorationThickness, TextStrSlot, TextUnderlineOffset, VariantEntry, VerticalAlign, ZIndex,
};

/// Parses and validates Tailwind CSS v4 utility classes at **compile time**, expanding
/// into a zero-cost 8-byte `Copy` `iss::TwStyle` handle backed by a pre-baked `.rodata`
/// `CompiledStyle`.
///
/// Invalid or unknown classes trigger a compile error naming the offending token.
#[proc_macro]
pub fn tw(input: TokenStream) -> TokenStream {
    let class_str = match extract_string_literal(input) {
        Ok(s) => s,
        Err(msg) => return compile_error_tokens(&msg),
    };

    let style = match parse_classes(&class_str) {
        Ok(s) => s,
        Err(err) => return compile_error_tokens(&err.diagnostic()),
    };

    emit_compiled_style(&style)
        .parse()
        .expect("generated TwStyle tokens must be valid Rust")
}

fn compile_error_tokens(msg: &str) -> TokenStream {
    format!("compile_error!({msg:?})")
        .parse()
        .expect("valid compile_error! invocation")
}

fn extract_string_literal(input: TokenStream) -> Result<String, String> {
    let mut iter = input.into_iter();
    let first = iter
        .next()
        .ok_or_else(|| String::from("tw! expects a string literal argument"))?;

    if iter.next().is_some() {
        return Err(String::from(
            "tw! expects a single string literal argument, found extra tokens",
        ));
    }

    match first {
        TokenTree::Literal(lit) => parse_rust_string_literal(&lit.to_string()),
        _ => Err(String::from("tw! expects a string literal argument")),
    }
}

fn parse_rust_string_literal(raw: &str) -> Result<String, String> {
    if let Some(rest) = raw.strip_prefix('r') {
        let hashes = rest.bytes().take_while(|&b| b == b'#').count();
        let after_hashes = &rest[hashes..];
        if !after_hashes.starts_with('"') {
            return Err(String::from("tw! expects a string literal"));
        }
        let suffix = format!("\"{}", "#".repeat(hashes));
        let inner = after_hashes
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix(&suffix))
            .ok_or_else(|| String::from("malformed raw string literal in tw!"))?;
        return Ok(inner.to_owned());
    }

    let inner = raw
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| String::from("tw! expects a string literal"))?;

    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some('"') => out.push('"'),
            Some('\'') => out.push('\''),
            Some('0') => out.push('\0'),
            Some('\n') => {
                while matches!(chars.peek(), Some(' ' | '\t' | '\n' | '\r')) {
                    chars.next();
                }
            }
            Some(other) => {
                return Err(format!("unsupported escape sequence '\\{other}' in tw!"));
            }
            None => return Err(String::from("unterminated escape sequence in tw!")),
        }
    }
    Ok(out)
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

fn emit_color(c: IssColor) -> String {
    format!("_i::IssColor::rgba({},{},{},{})", c.r, c.g, c.b, c.a)
}

fn emit_length(len: IssLength) -> String {
    match len {
        IssLength::Px(px) => format!("_i::IssLength::Px({px:?})"),
        IssLength::Full => String::from("_i::IssLength::Full"),
        IssLength::Auto => String::from("_i::IssLength::Auto"),
        IssLength::Fraction(n, d) => format!("_i::IssLength::Fraction({n},{d})"),
        IssLength::Percent(p) => format!("_i::IssLength::Percent({p:?})"),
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
        IssLength::Ch(c) => format!("_i::IssLength::Ch({c:?})"),
    }
}

fn emit_font_weight(fw: FontWeight) -> String {
    match fw {
        FontWeight::Custom(w) => format!("_i::FontWeight::Custom({w})"),
        other => format!("_i::FontWeight::{other:?}"),
    }
}

fn emit_font_stretch(fs: FontStretch) -> String {
    match fs {
        FontStretch::Percent(p) => format!("_i::FontStretch::Percent({p})"),
        other => format!("_i::FontStretch::{other:?}"),
    }
}

fn emit_letter_spacing(ls: LetterSpacing) -> String {
    match ls {
        LetterSpacing::Em(e) => format!("_i::LetterSpacing::Em({e:?})"),
        LetterSpacing::Px(px) => format!("_i::LetterSpacing::Px({px:?})"),
    }
}

fn emit_line_clamp(lc: LineClamp) -> String {
    match lc {
        LineClamp::None => String::from("_i::LineClamp::None"),
        LineClamp::Lines(n) => format!("_i::LineClamp::Lines({n})"),
    }
}

fn emit_decoration_color(dc: DecorationColor) -> String {
    match dc {
        DecorationColor::Color(c) => format!("_i::DecorationColor::Color({})", emit_color(c)),
        DecorationColor::Inherit => String::from("_i::DecorationColor::Inherit"),
        DecorationColor::Current => String::from("_i::DecorationColor::Current"),
    }
}

fn emit_decoration_thickness(dt: TextDecorationThickness) -> String {
    match dt {
        TextDecorationThickness::Auto => String::from("_i::TextDecorationThickness::Auto"),
        TextDecorationThickness::FromFont => String::from("_i::TextDecorationThickness::FromFont"),
        TextDecorationThickness::Px(px) => format!("_i::TextDecorationThickness::Px({px:?})"),
    }
}

fn emit_underline_offset(uo: TextUnderlineOffset) -> String {
    match uo {
        TextUnderlineOffset::Auto => String::from("_i::TextUnderlineOffset::Auto"),
        TextUnderlineOffset::Px(px) => format!("_i::TextUnderlineOffset::Px({px:?})"),
    }
}

fn emit_vertical_align(va: VerticalAlign) -> String {
    match va {
        VerticalAlign::Px(px) => format!("_i::VerticalAlign::Px({px:?})"),
        other => format!("_i::VerticalAlign::{other:?}"),
    }
}

fn emit_offset(o: IssOffset) -> String {
    match o {
        IssOffset::Px(px) => format!("_i::IssOffset::Px({px:?})"),
        IssOffset::Fraction(n, d) => format!("_i::IssOffset::Fraction({n},{d})"),
        IssOffset::Auto => String::from("_i::IssOffset::Auto"),
    }
}

fn emit_z_index(z: ZIndex) -> String {
    match z {
        ZIndex::Auto => String::from("_i::ZIndex::Auto"),
        ZIndex::Value(v) => format!("_i::ZIndex::Value({v})"),
    }
}

fn emit_aspect_ratio(ar: AspectRatio) -> String {
    match ar {
        AspectRatio::Auto => String::from("_i::AspectRatio::Auto"),
        AspectRatio::Ratio(w, h) => format!("_i::AspectRatio::Ratio({w:?},{h:?})"),
    }
}

fn emit_columns(c: Columns) -> String {
    match c {
        Columns::Auto => String::from("_i::Columns::Auto"),
        Columns::Count(n) => format!("_i::Columns::Count({n})"),
        Columns::Width(px) => format!("_i::Columns::Width({px:?})"),
    }
}

fn emit_grid_line(l: GridLine) -> String {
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
        GridTrackBound::Px(v) => format!("_i::GridTrackBound::Px({v:?})"),
        GridTrackBound::Percent(p) => format!("_i::GridTrackBound::Percent({p:?})"),
        GridTrackBound::Fr(f) => format!("_i::GridTrackBound::Fr({f:?})"),
    }
}

fn emit_grid_track(t: GridTrack) -> String {
    match t {
        GridTrack::Auto => String::from("_i::GridTrack::Auto"),
        GridTrack::MinContent => String::from("_i::GridTrack::MinContent"),
        GridTrack::MaxContent => String::from("_i::GridTrack::MaxContent"),
        GridTrack::Px(v) => format!("_i::GridTrack::Px({v:?})"),
        GridTrack::Percent(p) => format!("_i::GridTrack::Percent({p:?})"),
        GridTrack::Fr(f) => format!("_i::GridTrack::Fr({f:?})"),
        GridTrack::MinMax(a, b) => format!(
            "_i::GridTrack::MinMax({},{})",
            emit_grid_track_bound(a),
            emit_grid_track_bound(b)
        ),
    }
}

fn emit_compact_track(t: CompactGridTrack) -> String {
    format!(
        "_i::CompactGridTrack{{tag_a:{},tag_b:{},val_a:{:?},val_b:{:?}}}",
        t.tag_a, t.tag_b, t.val_a, t.val_b
    )
}

fn emit_grid_template(tpl: GridTemplate) -> String {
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

fn emit_line_height(lh: LineHeight) -> String {
    match lh {
        LineHeight::Relative(r) => format!("_i::LineHeight::Relative({r:?})"),
        LineHeight::Absolute(px) => format!("_i::LineHeight::Absolute({px:?})"),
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
        fields.push(format!("width:Some({})", emit_length(w)));
    }
    if let Some(h) = hot.height {
        fields.push(format!("height:Some({})", emit_length(h)));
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
    if let Some(v) = t.font_weight_custom { f.push(format!("font_weight_custom:Some({v})")); }
    if let Some(v) = t.font_smoothing { f.push(format!("font_smoothing:Some(_i::FontSmoothing::{v:?})")); }
    if let Some(v) = t.font_stretch { f.push(format!("font_stretch:Some({})", emit_font_stretch(v))); }
    if !t.font_variant_numeric.is_empty() { f.push(format!("font_variant_numeric:_i::FontVariantNumeric({})", t.font_variant_numeric.0)); }
    if let Some(v) = t.letter_spacing { f.push(format!("letter_spacing:Some({})", emit_letter_spacing(v))); }
    if let Some(v) = t.line_clamp { f.push(format!("line_clamp:Some({})", emit_line_clamp(v))); }
    if let Some(v) = t.list_style_type { f.push(format!("list_style_type:Some(_i::ListStyleType::{v:?})")); }
    if let Some(v) = t.list_style_position { f.push(format!("list_style_position:Some(_i::ListStylePosition::{v:?})")); }
    if let Some(v) = t.list_style_image { f.push(format!("list_style_image:Some(_i::ListStyleImage::{v:?})")); }
    if let Some(v) = t.text_color_keyword { f.push(format!("text_color_keyword:Some(_i::TextColorKeyword::{v:?})")); }
    if !t.decoration_line.is_empty() { f.push(format!("decoration_line:_i::TextDecorationLine({})", t.decoration_line.0)); }
    if let Some(v) = t.decoration_color { f.push(format!("decoration_color:Some({})", emit_decoration_color(v))); }
    if let Some(v) = t.decoration_style { f.push(format!("decoration_style:Some(_i::TextDecorationStyle::{v:?})")); }
    if let Some(v) = t.decoration_thickness { f.push(format!("decoration_thickness:Some({})", emit_decoration_thickness(v))); }
    if let Some(v) = t.underline_offset { f.push(format!("underline_offset:Some({})", emit_underline_offset(v))); }
    if let Some(v) = t.text_transform { f.push(format!("text_transform:Some(_i::TextTransform::{v:?})")); }
    if let Some(v) = t.text_overflow { f.push(format!("text_overflow:Some(_i::TextOverflow::{v:?})")); }
    if let Some(v) = t.text_wrap { f.push(format!("text_wrap:Some(_i::TextWrap::{v:?})")); }
    if t.text_indent.is_some() { f.push(format!("text_indent:{}", emit_opt_f32(t.text_indent))); }
    if let Some(v) = t.tab_size { f.push(format!("tab_size:Some({v})")); }
    if let Some(v) = t.vertical_align { f.push(format!("vertical_align:Some({})", emit_vertical_align(v))); }
    if let Some(v) = t.word_break { f.push(format!("word_break:Some(_i::WordBreak::{v:?})")); }
    if let Some(v) = t.overflow_wrap { f.push(format!("overflow_wrap:Some(_i::OverflowWrap::{v:?})")); }
    if let Some(v) = t.hyphens { f.push(format!("hyphens:Some(_i::Hyphens::{v:?})")); }
    if let Some(v) = t.content { f.push(format!("content:Some(_i::ContentValue::{v:?})")); }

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

fn emit_compact_shadow(s: CompactShadow) -> String {
    format!(
        "_i::CompactShadow{{dx_q:{},dy_q:{},blur_q:{},spread_q:{},color:{}}}",
        s.dx_q,
        s.dy_q,
        s.blur_q,
        s.spread_q,
        emit_color(s.color)
    )
}

fn emit_shadow_color(c: ShadowColor) -> String {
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
    if tr.translate_x != 0.0 { f.push(format!("translate_x:{:?}", tr.translate_x)); }
    if tr.translate_y != 0.0 { f.push(format!("translate_y:{:?}", tr.translate_y)); }
    if tr.translate_z != 0.0 { f.push(format!("translate_z:{:?}", tr.translate_z)); }
    if tr.origin_x != 50.0 { f.push(format!("origin_x:{:?}", tr.origin_x)); }
    if tr.origin_y != 50.0 { f.push(format!("origin_y:{:?}", tr.origin_y)); }
    if tr.persp_origin_x != 50.0 { f.push(format!("persp_origin_x:{:?}", tr.persp_origin_x)); }
    if tr.persp_origin_y != 50.0 { f.push(format!("persp_origin_y:{:?}", tr.persp_origin_y)); }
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

fn emit_svg_paint(p: SvgPaint) -> String {
    match p {
        SvgPaint::None => String::from("_i::SvgPaint::None"),
        SvgPaint::Inherit => String::from("_i::SvgPaint::Inherit"),
        SvgPaint::Current => String::from("_i::SvgPaint::Current"),
        SvgPaint::Color(c) => format!("_i::SvgPaint::Color({})", emit_color(c)),
    }
}

fn emit_accent_color(v: AccentColor) -> String {
    match v {
        AccentColor::Auto => String::from("_i::AccentColor::Auto"),
        AccentColor::Inherit => String::from("_i::AccentColor::Inherit"),
        AccentColor::Current => String::from("_i::AccentColor::Current"),
        AccentColor::Color(c) => format!("_i::AccentColor::Color({})", emit_color(c)),
        AccentColor::Custom => String::from("_i::AccentColor::Custom"),
    }
}

fn emit_caret_color(v: CaretColor) -> String {
    match v {
        CaretColor::Auto => String::from("_i::CaretColor::Auto"),
        CaretColor::Inherit => String::from("_i::CaretColor::Inherit"),
        CaretColor::Current => String::from("_i::CaretColor::Current"),
        CaretColor::Color(c) => format!("_i::CaretColor::Color({})", emit_color(c)),
        CaretColor::Custom => String::from("_i::CaretColor::Custom"),
    }
}

fn emit_scrollbar_color_part(v: ScrollbarColorPart) -> String {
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
    if m.duration_ms != 0.0 { f.push(format!("duration_ms:{:?}", m.duration_ms)); }
    if m.delay_ms != 0.0 { f.push(format!("delay_ms:{:?}", m.delay_ms)); }
    if m.bezier != [0.0; 4] {
        f.push(format!(
            "bezier:[{:?},{:?},{:?},{:?}]",
            m.bezier[0], m.bezier[1], m.bezier[2], m.bezier[3]
        ));
    }
    if m.fill_color != IssColor::TRANSPARENT {
        f.push(format!("fill_color:{}", emit_color(m.fill_color)));
    }
    if m.stroke_color != IssColor::TRANSPARENT {
        f.push(format!("stroke_color:{}", emit_color(m.stroke_color)));
    }
    if m.stroke_width != 0.0 { f.push(format!("stroke_width:{:?}", m.stroke_width)); }
    if f.is_empty() {
        String::from("_i::ColdMotionSvg::EMPTY")
    } else {
        format!("_i::ColdMotionSvg{{{},.._i::ColdMotionSvg::EMPTY}}", f.join(","))
    }
}

fn emit_bg_coord(c: BgCoord) -> String {
    match c {
        BgCoord::Percent(p) => format!("_i::BgCoord::Percent({p:?})"),
        BgCoord::Px(px) => format!("_i::BgCoord::Px({px:?})"),
    }
}

fn emit_bg_size_dim(d: BgSizeDim) -> String {
    match d {
        BgSizeDim::Auto => String::from("_i::BgSizeDim::Auto"),
        BgSizeDim::Percent(p) => format!("_i::BgSizeDim::Percent({p:?})"),
        BgSizeDim::Px(px) => format!("_i::BgSizeDim::Px({px:?})"),
    }
}

fn emit_outline_color(c: OutlineColor) -> String {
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
    if let Some(v) = b.attachment { f.push(format!("attachment:Some(_i::BgAttachment::{v:?})")); }
    if let Some(v) = b.clip { f.push(format!("clip:Some(_i::BgClip::{v:?})")); }
    if let Some(v) = b.origin { f.push(format!("origin:Some(_i::BgOrigin::{v:?})")); }
    if let Some(v) = b.color_keyword { f.push(format!("color_keyword:Some(_i::BgColorKeyword::{v:?})")); }
    if let Some(v) = b.repeat { f.push(format!("repeat:Some(_i::BgRepeat::{v:?})")); }
    if let Some(v) = b.image_kind { f.push(format!("image_kind:Some(_i::BgImageKind::{v:?})")); }
    if let Some(v) = b.linear_dir { f.push(format!("linear_dir:Some(_i::GradientDirection::{v:?})")); }
    if let Some(v) = b.radial_shape { f.push(format!("radial_shape:Some(_i::RadialShape::{v:?})")); }
    if let Some(v) = b.radial_extent { f.push(format!("radial_extent:Some(_i::RadialExtent::{v:?})")); }
    if let Some(v) = b.interp { f.push(format!("interp:Some(_i::GradientInterp::{v:?})")); }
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
        f.push(format!("border_color_keyword:Some(_i::BorderColorKeyword::{v:?})"));
    }
    if let Some(v) = b.border_style {
        f.push(format!("border_style:Some(_i::BorderStyle::{v:?})"));
    }
    if let Some(v) = b.divide_style {
        f.push(format!("divide_style:Some(_i::BorderStyle::{v:?})"));
    }
    if let Some(v) = b.divide_color_keyword {
        f.push(format!("divide_color_keyword:Some(_i::BorderColorKeyword::{v:?})"));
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
        f.push(format!("outline_color:Some({})", emit_outline_color(v)));
    }
    if let Some(v) = b.outline_style {
        f.push(format!("outline_style:Some(_i::OutlineStyle::{v:?})"));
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
        f.push(format!("grid_template_columns:Some({})", emit_grid_template(v)));
    }
    if let Some(v) = g.grid_template_rows {
        f.push(format!("grid_template_rows:Some({})", emit_grid_template(v)));
    }
    if (g.flags & ColdGrid::HAS_AUTO_COLS) != 0 {
        f.push(format!("grid_auto_columns_raw:{}", emit_compact_track(g.grid_auto_columns_raw)));
    }
    if (g.flags & ColdGrid::HAS_AUTO_ROWS) != 0 {
        f.push(format!("grid_auto_rows_raw:{}", emit_compact_track(g.grid_auto_rows_raw)));
    }
    if let Some(v) = g.grid_col_start {
        f.push(format!("grid_col_start:Some({})", emit_grid_line(v)));
    }
    if let Some(v) = g.grid_col_end {
        f.push(format!("grid_col_end:Some({})", emit_grid_line(v)));
    }
    if let Some(v) = g.grid_row_start {
        f.push(format!("grid_row_start:Some({})", emit_grid_line(v)));
    }
    if let Some(v) = g.grid_row_end {
        f.push(format!("grid_row_end:Some({})", emit_grid_line(v)));
    }
    if let Some(v) = g.grid_auto_flow {
        f.push(format!("grid_auto_flow:Some(_i::GridAutoFlow::{v:?})"));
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
    if let Some(v) = c.min_width { f.push(format!("min_width:Some({})", emit_length(v))); }
    if let Some(v) = c.max_width { f.push(format!("max_width:Some({})", emit_length(v))); }
    if let Some(v) = c.min_height { f.push(format!("min_height:Some({})", emit_length(v))); }
    if let Some(v) = c.max_height { f.push(format!("max_height:Some({})", emit_length(v))); }
    if let Some(v) = c.inline_size { f.push(format!("inline_size:Some({})", emit_length(v))); }
    if let Some(v) = c.min_inline_size { f.push(format!("min_inline_size:Some({})", emit_length(v))); }
    if let Some(v) = c.max_inline_size { f.push(format!("max_inline_size:Some({})", emit_length(v))); }
    if let Some(v) = c.block_size { f.push(format!("block_size:Some({})", emit_length(v))); }
    if let Some(v) = c.min_block_size { f.push(format!("min_block_size:Some({})", emit_length(v))); }
    if let Some(v) = c.max_block_size { f.push(format!("max_block_size:Some({})", emit_length(v))); }
    if let Some(v) = c.flex_basis { f.push(format!("flex_basis:Some({})", emit_length(v))); }
    if let Some(v) = c.pos_top { f.push(format!("pos_top:Some({})", emit_offset(v))); }
    if let Some(v) = c.pos_right { f.push(format!("pos_right:Some({})", emit_offset(v))); }
    if let Some(v) = c.pos_bottom { f.push(format!("pos_bottom:Some({})", emit_offset(v))); }
    if let Some(v) = c.pos_left { f.push(format!("pos_left:Some({})", emit_offset(v))); }
    if c.space_x.is_some() { f.push(format!("space_x:{}", emit_opt_f32(c.space_x))); }
    if c.space_y.is_some() { f.push(format!("space_y:{}", emit_opt_f32(c.space_y))); }
    if c.flex_grow.is_some() { f.push(format!("flex_grow:{}", emit_opt_f32(c.flex_grow))); }
    if c.flex_shrink.is_some() { f.push(format!("flex_shrink:{}", emit_opt_f32(c.flex_shrink))); }
    if c.ring_width.is_some() { f.push(format!("ring_width:{}", emit_opt_f32(c.ring_width))); }
    if c.divide_x.is_some() { f.push(format!("divide_x:{}", emit_opt_f32(c.divide_x))); }
    if c.divide_y.is_some() { f.push(format!("divide_y:{}", emit_opt_f32(c.divide_y))); }
    if let Some(v) = c.aspect_ratio { f.push(format!("aspect_ratio:Some({})", emit_aspect_ratio(v))); }
    if let Some(v) = c.columns { f.push(format!("columns:Some({})", emit_columns(v))); }
    if c.flags != 0 { f.push(format!("flags:{:#x}", c.flags)); }
    if c.ring_color().is_some() { f.push(format!("ring_color_raw:{}", emit_color(c.ring_color_raw))); }
    if c.divide_color().is_some() { f.push(format!("divide_color_raw:{}", emit_color(c.divide_color_raw))); }
    if let Some(v) = c.z_index { f.push(format!("z_index:Some({})", emit_z_index(v))); }
    if c.order().is_some() { f.push(format!("order_raw:{}", c.order_raw)); }

    if f.is_empty() {
        String::from("_i::ColdLayout::EMPTY")
    } else {
        format!("_i::ColdLayout{{{},.._i::ColdLayout::EMPTY}}", f.join(","))
    }
}

fn emit_op(op: StyleOp) -> String {
    match op {
        StyleOp::Pad { mask, px } => format!("_i::StyleOp::Pad{{mask:{mask},px:{px:?}}}"),
        StyleOp::Margin { mask, px } => format!("_i::StyleOp::Margin{{mask:{mask},px:{px:?}}}"),
        StyleOp::MarginAuto(m) => format!("_i::StyleOp::MarginAuto({m})"),
        StyleOp::MarginXAuto => String::from("_i::StyleOp::MarginXAuto"),
        StyleOp::SpaceX(px) => format!("_i::StyleOp::SpaceX({px:?})"),
        StyleOp::SpaceY(px) => format!("_i::StyleOp::SpaceY({px:?})"),
        StyleOp::SpaceXReverse => String::from("_i::StyleOp::SpaceXReverse"),
        StyleOp::SpaceYReverse => String::from("_i::StyleOp::SpaceYReverse"),
        StyleOp::Gap { mask, px } => format!("_i::StyleOp::Gap{{mask:{mask},px:{px:?}}}"),
        StyleOp::Width(l) => format!("_i::StyleOp::Width({})", emit_length(l)),
        StyleOp::Height(l) => format!("_i::StyleOp::Height({})", emit_length(l)),
        StyleOp::MinWidth(l) => format!("_i::StyleOp::MinWidth({})", emit_length(l)),
        StyleOp::MaxWidth(l) => format!("_i::StyleOp::MaxWidth({})", emit_length(l)),
        StyleOp::MinHeight(l) => format!("_i::StyleOp::MinHeight({})", emit_length(l)),
        StyleOp::MaxHeight(l) => format!("_i::StyleOp::MaxHeight({})", emit_length(l)),
        StyleOp::InlineSize(l) => format!("_i::StyleOp::InlineSize({})", emit_length(l)),
        StyleOp::MinInlineSize(l) => format!("_i::StyleOp::MinInlineSize({})", emit_length(l)),
        StyleOp::MaxInlineSize(l) => format!("_i::StyleOp::MaxInlineSize({})", emit_length(l)),
        StyleOp::BlockSize(l) => format!("_i::StyleOp::BlockSize({})", emit_length(l)),
        StyleOp::MinBlockSize(l) => format!("_i::StyleOp::MinBlockSize({})", emit_length(l)),
        StyleOp::MaxBlockSize(l) => format!("_i::StyleOp::MaxBlockSize({})", emit_length(l)),
        StyleOp::AspectRatio(ar) => format!("_i::StyleOp::AspectRatio({})", emit_aspect_ratio(ar)),
        StyleOp::Columns(c) => format!("_i::StyleOp::Columns({})", emit_columns(c)),
        StyleOp::BreakBefore(v) => format!("_i::StyleOp::BreakBefore(_i::BreakEdge::{v:?})"),
        StyleOp::BreakAfter(v) => format!("_i::StyleOp::BreakAfter(_i::BreakEdge::{v:?})"),
        StyleOp::BreakInside(v) => format!("_i::StyleOp::BreakInside(_i::BreakInside::{v:?})"),
        StyleOp::BoxDecorationBreak(v) => format!("_i::StyleOp::BoxDecorationBreak(_i::BoxDecorationBreak::{v:?})"),
        StyleOp::BoxSizing(v) => format!("_i::StyleOp::BoxSizing(_i::BoxSizing::{v:?})"),
        StyleOp::Display(v) => format!("_i::StyleOp::Display(_i::Display::{v:?})"),
        StyleOp::Visibility(v) => format!("_i::StyleOp::Visibility(_i::Visibility::{v:?})"),
        StyleOp::Float(v) => format!("_i::StyleOp::Float(_i::Float::{v:?})"),
        StyleOp::Clear(v) => format!("_i::StyleOp::Clear(_i::Clear::{v:?})"),
        StyleOp::Isolation(v) => format!("_i::StyleOp::Isolation(_i::Isolation::{v:?})"),
        StyleOp::ObjectFit(v) => format!("_i::StyleOp::ObjectFit(_i::ObjectFit::{v:?})"),
        StyleOp::ObjectPosition(v) => format!("_i::StyleOp::ObjectPosition(_i::ObjectPosition::{v:?})"),
        StyleOp::FlexDirection(v) => format!("_i::StyleOp::FlexDirection(_i::FlexDirection::{v:?})"),
        StyleOp::FlexWrap(v) => format!("_i::StyleOp::FlexWrap(_i::FlexWrap::{v:?})"),
        StyleOp::FlexBasis(l) => format!("_i::StyleOp::FlexBasis({})", emit_length(l)),
        StyleOp::FlexGrow(g) => format!("_i::StyleOp::FlexGrow({g:?})"),
        StyleOp::FlexShrink(s) => format!("_i::StyleOp::FlexShrink({s:?})"),
        StyleOp::Order(o) => format!("_i::StyleOp::Order({o})"),
        StyleOp::GridColsNone => String::from("_i::StyleOp::GridColsNone"),
        StyleOp::GridColsSubgrid => String::from("_i::StyleOp::GridColsSubgrid"),
        StyleOp::GridColsRepeat(n) => format!("_i::StyleOp::GridColsRepeat({n})"),
        StyleOp::GridColsResetTracks => String::from("_i::StyleOp::GridColsResetTracks"),
        StyleOp::GridColsPushTrack(tr) => format!("_i::StyleOp::GridColsPushTrack({})", emit_compact_track(tr)),
        StyleOp::GridRowsNone => String::from("_i::StyleOp::GridRowsNone"),
        StyleOp::GridRowsSubgrid => String::from("_i::StyleOp::GridRowsSubgrid"),
        StyleOp::GridRowsRepeat(n) => format!("_i::StyleOp::GridRowsRepeat({n})"),
        StyleOp::GridRowsResetTracks => String::from("_i::StyleOp::GridRowsResetTracks"),
        StyleOp::GridRowsPushTrack(tr) => format!("_i::StyleOp::GridRowsPushTrack({})", emit_compact_track(tr)),
        StyleOp::GridColStart(l) => format!("_i::StyleOp::GridColStart({})", emit_grid_line(l)),
        StyleOp::GridColEnd(l) => format!("_i::StyleOp::GridColEnd({})", emit_grid_line(l)),
        StyleOp::GridRowStart(l) => format!("_i::StyleOp::GridRowStart({})", emit_grid_line(l)),
        StyleOp::GridRowEnd(l) => format!("_i::StyleOp::GridRowEnd({})", emit_grid_line(l)),
        StyleOp::GridAutoFlow(v) => format!("_i::StyleOp::GridAutoFlow(_i::GridAutoFlow::{v:?})"),
        StyleOp::GridAutoColumns(tr) => format!("_i::StyleOp::GridAutoColumns({})", emit_compact_track(tr)),
        StyleOp::GridAutoRows(tr) => format!("_i::StyleOp::GridAutoRows({})", emit_compact_track(tr)),
        StyleOp::JustifyContent(v) => format!("_i::StyleOp::JustifyContent(_i::JustifyContent::{v:?})"),
        StyleOp::JustifyItems(v) => format!("_i::StyleOp::JustifyItems(_i::JustifyItems::{v:?})"),
        StyleOp::JustifySelf(v) => format!("_i::StyleOp::JustifySelf(_i::JustifySelf::{v:?})"),
        StyleOp::AlignContent(v) => format!("_i::StyleOp::AlignContent(_i::AlignContent::{v:?})"),
        StyleOp::AlignItems(v) => format!("_i::StyleOp::AlignItems(_i::AlignItems::{v:?})"),
        StyleOp::AlignSelf(v) => format!("_i::StyleOp::AlignSelf(_i::AlignSelf::{v:?})"),
        StyleOp::OverflowX(v) => format!("_i::StyleOp::OverflowX(_i::Overflow::{v:?})"),
        StyleOp::OverflowY(v) => format!("_i::StyleOp::OverflowY(_i::Overflow::{v:?})"),
        StyleOp::OverscrollX(v) => format!("_i::StyleOp::OverscrollX(_i::OverscrollBehavior::{v:?})"),
        StyleOp::OverscrollY(v) => format!("_i::StyleOp::OverscrollY(_i::OverscrollBehavior::{v:?})"),
        StyleOp::Position(v) => format!("_i::StyleOp::Position(_i::Position::{v:?})"),
        StyleOp::PosTop(o) => format!("_i::StyleOp::PosTop({})", emit_offset(o)),
        StyleOp::PosRight(o) => format!("_i::StyleOp::PosRight({})", emit_offset(o)),
        StyleOp::PosBottom(o) => format!("_i::StyleOp::PosBottom({})", emit_offset(o)),
        StyleOp::PosLeft(o) => format!("_i::StyleOp::PosLeft({})", emit_offset(o)),
        StyleOp::ZIndex(z) => format!("_i::StyleOp::ZIndex({})", emit_z_index(z)),
        StyleOp::Bg(c) => format!("_i::StyleOp::Bg({})", emit_color(c)),
        StyleOp::BgColorKeyword(v) => format!("_i::StyleOp::BgColorKeyword(_i::BgColorKeyword::{v:?})"),
        StyleOp::BgAttachment(v) => format!("_i::StyleOp::BgAttachment(_i::BgAttachment::{v:?})"),
        StyleOp::BgClip(v) => format!("_i::StyleOp::BgClip(_i::BgClip::{v:?})"),
        StyleOp::BgOrigin(v) => format!("_i::StyleOp::BgOrigin(_i::BgOrigin::{v:?})"),
        StyleOp::BgPositionPreset(v) => format!("_i::StyleOp::BgPositionPreset(_i::BgPositionPreset::{v:?})"),
        StyleOp::BgPosX(c) => format!("_i::StyleOp::BgPosX({})", emit_bg_coord(c)),
        StyleOp::BgPosY(c) => format!("_i::StyleOp::BgPosY({})", emit_bg_coord(c)),
        StyleOp::BgRepeat(v) => format!("_i::StyleOp::BgRepeat(_i::BgRepeat::{v:?})"),
        StyleOp::BgSizePreset(v) => format!("_i::StyleOp::BgSizePreset(_i::BgSizePreset::{v:?})"),
        StyleOp::BgSizeX(d) => format!("_i::StyleOp::BgSizeX({})", emit_bg_size_dim(d)),
        StyleOp::BgSizeY(d) => format!("_i::StyleOp::BgSizeY({})", emit_bg_size_dim(d)),
        StyleOp::BgImageNone => String::from("_i::StyleOp::BgImageNone"),
        StyleOp::BgLinearDir(v) => format!("_i::StyleOp::BgLinearDir(_i::GradientDirection::{v:?})"),
        StyleOp::BgLinearAngle(deg) => format!("_i::StyleOp::BgLinearAngle({deg:?})"),
        StyleOp::BgRadial => String::from("_i::StyleOp::BgRadial"),
        StyleOp::BgRadialShape(v) => format!("_i::StyleOp::BgRadialShape(_i::RadialShape::{v:?})"),
        StyleOp::BgRadialExtent(v) => format!("_i::StyleOp::BgRadialExtent(_i::RadialExtent::{v:?})"),
        StyleOp::BgGradAtX(c) => format!("_i::StyleOp::BgGradAtX({})", emit_bg_coord(c)),
        StyleOp::BgGradAtY(c) => format!("_i::StyleOp::BgGradAtY({})", emit_bg_coord(c)),
        StyleOp::BgConic(deg) => format!("_i::StyleOp::BgConic({deg:?})"),
        StyleOp::BgInterp(v) => format!("_i::StyleOp::BgInterp(_i::GradientInterp::{v:?})"),
        StyleOp::BgFromColor(c) => format!("_i::StyleOp::BgFromColor({})", emit_color(c)),
        StyleOp::BgFromColorKeyword(v) => format!("_i::StyleOp::BgFromColorKeyword(_i::BgColorKeyword::{v:?})"),
        StyleOp::BgFromPos(p) => format!("_i::StyleOp::BgFromPos({p:?})"),
        StyleOp::BgViaColor(c) => format!("_i::StyleOp::BgViaColor({})", emit_color(c)),
        StyleOp::BgViaColorKeyword(v) => format!("_i::StyleOp::BgViaColorKeyword(_i::BgColorKeyword::{v:?})"),
        StyleOp::BgViaPos(p) => format!("_i::StyleOp::BgViaPos({p:?})"),
        StyleOp::BgViaNone => String::from("_i::StyleOp::BgViaNone"),
        StyleOp::BgToColor(c) => format!("_i::StyleOp::BgToColor({})", emit_color(c)),
        StyleOp::BgToColorKeyword(v) => format!("_i::StyleOp::BgToColorKeyword(_i::BgColorKeyword::{v:?})"),
        StyleOp::BgToPos(p) => format!("_i::StyleOp::BgToPos({p:?})"),
        StyleOp::BgImageStrReset => String::from("_i::StyleOp::BgImageStrReset"),
        StyleOp::BgImageStrChunk { len, bytes } => {
            format!("_i::StyleOp::BgImageStrChunk{{len:{len},bytes:{bytes:?}}}")
        }
        StyleOp::Opacity(op) => format!("_i::StyleOp::Opacity({op:?})"),
        StyleOp::BorderWidth { mask, px } => format!("_i::StyleOp::BorderWidth{{mask:{mask},px:{px:?}}}"),
        StyleOp::BorderColor(c) => format!("_i::StyleOp::BorderColor({})", emit_color(c)),
        StyleOp::BorderSideColor { mask, color } => {
            format!("_i::StyleOp::BorderSideColor{{mask:{mask},color:{}}}", emit_color(color))
        }
        StyleOp::BorderSideColorKeyword { mask, kw } => {
            format!("_i::StyleOp::BorderSideColorKeyword{{mask:{mask},kw:_i::BorderColorKeyword::{kw:?}}}")
        }
        StyleOp::BorderColorKeyword(v) => format!("_i::StyleOp::BorderColorKeyword(_i::BorderColorKeyword::{v:?})"),
        StyleOp::BorderStyle(v) => format!("_i::StyleOp::BorderStyle(_i::BorderStyle::{v:?})"),
        StyleOp::BorderRadius { mask, px } => format!("_i::StyleOp::BorderRadius{{mask:{mask},px:{px:?}}}"),
        StyleOp::RingWidth(w) => format!("_i::StyleOp::RingWidth({w:?})"),
        StyleOp::RingColor(c) => format!("_i::StyleOp::RingColor({})", emit_color(c)),
        StyleOp::DivideX(w) => format!("_i::StyleOp::DivideX({w:?})"),
        StyleOp::DivideY(w) => format!("_i::StyleOp::DivideY({w:?})"),
        StyleOp::DivideColor(c) => format!("_i::StyleOp::DivideColor({})", emit_color(c)),
        StyleOp::DivideColorKeyword(v) => format!("_i::StyleOp::DivideColorKeyword(_i::BorderColorKeyword::{v:?})"),
        StyleOp::DivideStyle(v) => format!("_i::StyleOp::DivideStyle(_i::BorderStyle::{v:?})"),
        StyleOp::DivideXReverse => String::from("_i::StyleOp::DivideXReverse"),
        StyleOp::DivideYReverse => String::from("_i::StyleOp::DivideYReverse"),
        StyleOp::OutlineWidth(w) => format!("_i::StyleOp::OutlineWidth({w:?})"),
        StyleOp::OutlineColor(c) => format!("_i::StyleOp::OutlineColor({})", emit_outline_color(c)),
        StyleOp::OutlineStyle(v) => format!("_i::StyleOp::OutlineStyle(_i::OutlineStyle::{v:?})"),
        StyleOp::OutlineOffset(px) => format!("_i::StyleOp::OutlineOffset({px:?})"),
        StyleOp::FontSize { px, paired_lh_idx } => format!("_i::StyleOp::FontSize{{px:{px:?},paired_lh_idx:{paired_lh_idx}}}"),
        StyleOp::LineHeight(lh) => format!("_i::StyleOp::LineHeight({})", emit_line_height(lh)),
        StyleOp::FontWeight(v) => format!("_i::StyleOp::FontWeight({})", emit_font_weight(v)),
        StyleOp::FontFamily(v) => format!("_i::StyleOp::FontFamily(_i::FontFamily::{v:?})"),
        StyleOp::FontStyle(v) => format!("_i::StyleOp::FontStyle(_i::FontStyle::{v:?})"),
        StyleOp::FontSmoothing(v) => format!("_i::StyleOp::FontSmoothing(_i::FontSmoothing::{v:?})"),
        StyleOp::FontStretch(v) => format!("_i::StyleOp::FontStretch({})", emit_font_stretch(v)),
        StyleOp::FontVariantNumeric(v) => format!("_i::StyleOp::FontVariantNumeric(_i::FontVariantNumeric({}))", v.0),
        StyleOp::LetterSpacing(v) => format!("_i::StyleOp::LetterSpacing({})", emit_letter_spacing(v)),
        StyleOp::LineClamp(v) => format!("_i::StyleOp::LineClamp({})", emit_line_clamp(v)),
        StyleOp::ListStyleType(v) => format!("_i::StyleOp::ListStyleType(_i::ListStyleType::{v:?})"),
        StyleOp::ListStylePosition(v) => format!("_i::StyleOp::ListStylePosition(_i::ListStylePosition::{v:?})"),
        StyleOp::ListStyleImage(v) => format!("_i::StyleOp::ListStyleImage(_i::ListStyleImage::{v:?})"),
        StyleOp::TextColor(c) => format!("_i::StyleOp::TextColor({})", emit_color(c)),
        StyleOp::TextColorKeyword(v) => format!("_i::StyleOp::TextColorKeyword(_i::TextColorKeyword::{v:?})"),
        StyleOp::TextAlign(v) => format!("_i::StyleOp::TextAlign(_i::TextAlign::{v:?})"),
        StyleOp::TextDecorationLine(v) => format!("_i::StyleOp::TextDecorationLine(_i::TextDecorationLine({}))", v.0),
        StyleOp::TextDecorationColor(v) => format!("_i::StyleOp::TextDecorationColor({})", emit_decoration_color(v)),
        StyleOp::TextDecorationStyle(v) => format!("_i::StyleOp::TextDecorationStyle(_i::TextDecorationStyle::{v:?})"),
        StyleOp::TextDecorationThickness(v) => format!("_i::StyleOp::TextDecorationThickness({})", emit_decoration_thickness(v)),
        StyleOp::TextUnderlineOffset(v) => format!("_i::StyleOp::TextUnderlineOffset({})", emit_underline_offset(v)),
        StyleOp::TextTransform(v) => format!("_i::StyleOp::TextTransform(_i::TextTransform::{v:?})"),
        StyleOp::TextOverflow(v) => format!("_i::StyleOp::TextOverflow(_i::TextOverflow::{v:?})"),
        StyleOp::TextWrap(v) => format!("_i::StyleOp::TextWrap(_i::TextWrap::{v:?})"),
        StyleOp::TextIndent(px) => format!("_i::StyleOp::TextIndent({px:?})"),
        StyleOp::TabSize(n) => format!("_i::StyleOp::TabSize({n})"),
        StyleOp::VerticalAlign(v) => format!("_i::StyleOp::VerticalAlign({})", emit_vertical_align(v)),
        StyleOp::WhiteSpace(v) => format!("_i::StyleOp::WhiteSpace(_i::WhiteSpace::{v:?})"),
        StyleOp::WhitespaceNowrap => String::from("_i::StyleOp::WhitespaceNowrap"),
        StyleOp::Truncate => String::from("_i::StyleOp::Truncate"),
        StyleOp::WordBreak(v) => format!("_i::StyleOp::WordBreak(_i::WordBreak::{v:?})"),
        StyleOp::OverflowWrap(v) => format!("_i::StyleOp::OverflowWrap(_i::OverflowWrap::{v:?})"),
        StyleOp::Hyphens(v) => format!("_i::StyleOp::Hyphens(_i::Hyphens::{v:?})"),
        StyleOp::ContentValue(v) => format!("_i::StyleOp::ContentValue(_i::ContentValue::{v:?})"),
        StyleOp::TextStrReset(s) => format!("_i::StyleOp::TextStrReset(_i::TextStrSlot::{s:?})"),
        StyleOp::TextStrChunk { slot, len, bytes } => format!(
            "_i::StyleOp::TextStrChunk{{slot:_i::TextStrSlot::{slot:?},len:{len},bytes:{bytes:?}}}"
        ),
        StyleOp::Shadow(v) => format!("_i::StyleOp::Shadow(_i::ShadowPreset::{v:?})"),
        StyleOp::ShadowColor(c) => format!("_i::StyleOp::ShadowColor({})", emit_shadow_color(c)),
        StyleOp::ShadowAlpha(a) => format!("_i::StyleOp::ShadowAlpha({a:?})"),
        StyleOp::ShadowCustom(s) => format!("_i::StyleOp::ShadowCustom({})", emit_compact_shadow(s)),
        StyleOp::InsetShadow(v) => format!("_i::StyleOp::InsetShadow(_i::InsetShadowPreset::{v:?})"),
        StyleOp::InsetShadowColor(c) => format!("_i::StyleOp::InsetShadowColor({})", emit_shadow_color(c)),
        StyleOp::InsetShadowAlpha(a) => format!("_i::StyleOp::InsetShadowAlpha({a:?})"),
        StyleOp::InsetShadowCustom(s) => format!("_i::StyleOp::InsetShadowCustom({})", emit_compact_shadow(s)),
        StyleOp::RingInset => String::from("_i::StyleOp::RingInset"),
        StyleOp::RingColorKeyword(v) => format!("_i::StyleOp::RingColorKeyword(_i::BorderColorKeyword::{v:?})"),
        StyleOp::InsetRingWidth(w) => format!("_i::StyleOp::InsetRingWidth({w:?})"),
        StyleOp::InsetRingColor(c) => format!("_i::StyleOp::InsetRingColor({})", emit_shadow_color(c)),
        StyleOp::TextShadow(v) => format!("_i::StyleOp::TextShadow(_i::TextShadowPreset::{v:?})"),
        StyleOp::TextShadowColor(c) => format!("_i::StyleOp::TextShadowColor({})", emit_shadow_color(c)),
        StyleOp::TextShadowAlpha(a) => format!("_i::StyleOp::TextShadowAlpha({a:?})"),
        StyleOp::TextShadowCustom(s) => format!("_i::StyleOp::TextShadowCustom({})", emit_compact_shadow(s)),
        StyleOp::MixBlendMode(v) => format!("_i::StyleOp::MixBlendMode(_i::MixBlendMode::{v:?})"),
        StyleOp::BgBlendMode(v) => format!("_i::StyleOp::BgBlendMode(_i::BgBlendMode::{v:?})"),
        StyleOp::MaskClip(v) => format!("_i::StyleOp::MaskClip(_i::MaskClip::{v:?})"),
        StyleOp::MaskComposite(v) => format!("_i::StyleOp::MaskComposite(_i::MaskComposite::{v:?})"),
        StyleOp::MaskMode(v) => format!("_i::StyleOp::MaskMode(_i::MaskMode::{v:?})"),
        StyleOp::MaskOrigin(v) => format!("_i::StyleOp::MaskOrigin(_i::MaskOrigin::{v:?})"),
        StyleOp::MaskPosPreset(v) => format!("_i::StyleOp::MaskPosPreset(_i::BgPositionPreset::{v:?})"),
        StyleOp::MaskPosX(c) => format!("_i::StyleOp::MaskPosX({})", emit_bg_coord(c)),
        StyleOp::MaskPosY(c) => format!("_i::StyleOp::MaskPosY({})", emit_bg_coord(c)),
        StyleOp::MaskRepeat(v) => format!("_i::StyleOp::MaskRepeat(_i::MaskRepeat::{v:?})"),
        StyleOp::MaskSizePreset(v) => format!("_i::StyleOp::MaskSizePreset(_i::BgSizePreset::{v:?})"),
        StyleOp::MaskSizeX(d) => format!("_i::StyleOp::MaskSizeX({})", emit_bg_size_dim(d)),
        StyleOp::MaskSizeY(d) => format!("_i::StyleOp::MaskSizeY({})", emit_bg_size_dim(d)),
        StyleOp::MaskType(v) => format!("_i::StyleOp::MaskType(_i::MaskType::{v:?})"),
        StyleOp::MaskNone => String::from("_i::StyleOp::MaskNone"),
        StyleOp::MaskLinearAngle(deg) => format!("_i::StyleOp::MaskLinearAngle({deg:?})"),
        StyleOp::MaskRadial => String::from("_i::StyleOp::MaskRadial"),
        StyleOp::MaskRadialShape(v) => format!("_i::StyleOp::MaskRadialShape(_i::RadialShape::{v:?})"),
        StyleOp::MaskRadialExtent(v) => format!("_i::StyleOp::MaskRadialExtent(_i::RadialExtent::{v:?})"),
        StyleOp::MaskRadialAtX(c) => format!("_i::StyleOp::MaskRadialAtX({})", emit_bg_coord(c)),
        StyleOp::MaskRadialAtY(c) => format!("_i::StyleOp::MaskRadialAtY({})", emit_bg_coord(c)),
        StyleOp::MaskConicAngle(deg) => format!("_i::StyleOp::MaskConicAngle({deg:?})"),
        StyleOp::MaskStopColor { mask, is_to, color } => format!(
            "_i::StyleOp::MaskStopColor{{mask:{mask},is_to:{is_to},color:{}}}",
            emit_color(color)
        ),
        StyleOp::MaskStopPos { mask, is_to, is_px, val } => format!(
            "_i::StyleOp::MaskStopPos{{mask:{mask},is_to:{is_to},is_px:{is_px},val:{val:?}}}"
        ),
        StyleOp::FilterNone => String::from("_i::StyleOp::FilterNone"),
        StyleOp::FilterBlur(v) => format!("_i::StyleOp::FilterBlur({v:?})"),
        StyleOp::FilterBlurNone => String::from("_i::StyleOp::FilterBlurNone"),
        StyleOp::FilterBrightness(v) => format!("_i::StyleOp::FilterBrightness({v:?})"),
        StyleOp::FilterContrast(v) => format!("_i::StyleOp::FilterContrast({v:?})"),
        StyleOp::FilterDropShadow(v) => format!("_i::StyleOp::FilterDropShadow(_i::DropShadowPreset::{v:?})"),
        StyleOp::FilterDropShadowColor(c) => format!("_i::StyleOp::FilterDropShadowColor({})", emit_shadow_color(c)),
        StyleOp::FilterDropShadowAlpha(a) => format!("_i::StyleOp::FilterDropShadowAlpha({a:?})"),
        StyleOp::FilterDropShadowCustom(s) => format!("_i::StyleOp::FilterDropShadowCustom({})", emit_compact_shadow(s)),
        StyleOp::FilterGrayscale(v) => format!("_i::StyleOp::FilterGrayscale({v:?})"),
        StyleOp::FilterHueRotate(v) => format!("_i::StyleOp::FilterHueRotate({v:?})"),
        StyleOp::FilterInvert(v) => format!("_i::StyleOp::FilterInvert({v:?})"),
        StyleOp::FilterSaturate(v) => format!("_i::StyleOp::FilterSaturate({v:?})"),
        StyleOp::FilterSepia(v) => format!("_i::StyleOp::FilterSepia({v:?})"),
        StyleOp::BackdropFilterNone => String::from("_i::StyleOp::BackdropFilterNone"),
        StyleOp::BackdropBlur(v) => format!("_i::StyleOp::BackdropBlur({v:?})"),
        StyleOp::BackdropBlurNone => String::from("_i::StyleOp::BackdropBlurNone"),
        StyleOp::BackdropBrightness(v) => format!("_i::StyleOp::BackdropBrightness({v:?})"),
        StyleOp::BackdropContrast(v) => format!("_i::StyleOp::BackdropContrast({v:?})"),
        StyleOp::BackdropGrayscale(v) => format!("_i::StyleOp::BackdropGrayscale({v:?})"),
        StyleOp::BackdropHueRotate(v) => format!("_i::StyleOp::BackdropHueRotate({v:?})"),
        StyleOp::BackdropInvert(v) => format!("_i::StyleOp::BackdropInvert({v:?})"),
        StyleOp::BackdropOpacity(v) => format!("_i::StyleOp::BackdropOpacity({v:?})"),
        StyleOp::BackdropSaturate(v) => format!("_i::StyleOp::BackdropSaturate({v:?})"),
        StyleOp::BackdropSepia(v) => format!("_i::StyleOp::BackdropSepia({v:?})"),
        StyleOp::BorderCollapse(v) => format!("_i::StyleOp::BorderCollapse(_i::BorderCollapse::{v:?})"),
        StyleOp::BorderSpacing(v) => format!("_i::StyleOp::BorderSpacing({v:?})"),
        StyleOp::BorderSpacingX(v) => format!("_i::StyleOp::BorderSpacingX({v:?})"),
        StyleOp::BorderSpacingY(v) => format!("_i::StyleOp::BorderSpacingY({v:?})"),
        StyleOp::TableLayout(v) => format!("_i::StyleOp::TableLayout(_i::TableLayout::{v:?})"),
        StyleOp::CaptionSide(v) => format!("_i::StyleOp::CaptionSide(_i::CaptionSide::{v:?})"),
        StyleOp::BackfaceVisibility(v) => format!("_i::StyleOp::BackfaceVisibility(_i::BackfaceVisibility::{v:?})"),
        StyleOp::Perspective(v) => format!("_i::StyleOp::Perspective({v:?})"),
        StyleOp::PerspectiveNone => String::from("_i::StyleOp::PerspectiveNone"),
        StyleOp::PerspectiveOriginPreset(v) => format!("_i::StyleOp::PerspectiveOriginPreset(_i::BgPositionPreset::{v:?})"),
        StyleOp::PerspectiveOriginX(c) => format!("_i::StyleOp::PerspectiveOriginX({})", emit_bg_coord(c)),
        StyleOp::PerspectiveOriginY(c) => format!("_i::StyleOp::PerspectiveOriginY({})", emit_bg_coord(c)),
        StyleOp::Rotate(v) => format!("_i::StyleOp::Rotate({v:?})"),
        StyleOp::RotateNone => String::from("_i::StyleOp::RotateNone"),
        StyleOp::RotateX(v) => format!("_i::StyleOp::RotateX({v:?})"),
        StyleOp::RotateY(v) => format!("_i::StyleOp::RotateY({v:?})"),
        StyleOp::RotateZ(v) => format!("_i::StyleOp::RotateZ({v:?})"),
        StyleOp::Scale(v) => format!("_i::StyleOp::Scale({v:?})"),
        StyleOp::ScaleX(v) => format!("_i::StyleOp::ScaleX({v:?})"),
        StyleOp::ScaleY(v) => format!("_i::StyleOp::ScaleY({v:?})"),
        StyleOp::ScaleZ(v) => format!("_i::StyleOp::ScaleZ({v:?})"),
        StyleOp::Scale3d => String::from("_i::StyleOp::Scale3d"),
        StyleOp::ScaleNone => String::from("_i::StyleOp::ScaleNone"),
        StyleOp::Skew(v) => format!("_i::StyleOp::Skew({v:?})"),
        StyleOp::SkewX(v) => format!("_i::StyleOp::SkewX({v:?})"),
        StyleOp::SkewY(v) => format!("_i::StyleOp::SkewY({v:?})"),
        StyleOp::TransformNone => String::from("_i::StyleOp::TransformNone"),
        StyleOp::TransformGpu => String::from("_i::StyleOp::TransformGpu"),
        StyleOp::TransformCpu => String::from("_i::StyleOp::TransformCpu"),
        StyleOp::TransformOriginPreset(v) => format!("_i::StyleOp::TransformOriginPreset(_i::BgPositionPreset::{v:?})"),
        StyleOp::TransformOriginX(c) => format!("_i::StyleOp::TransformOriginX({})", emit_bg_coord(c)),
        StyleOp::TransformOriginY(c) => format!("_i::StyleOp::TransformOriginY({})", emit_bg_coord(c)),
        StyleOp::TransformOriginZ(v) => format!("_i::StyleOp::TransformOriginZ({v:?})"),
        StyleOp::TransformOriginClearZ => String::from("_i::StyleOp::TransformOriginClearZ"),
        StyleOp::TransformStyle(v) => format!("_i::StyleOp::TransformStyle(_i::TransformStyle::{v:?})"),
        StyleOp::Translate(c) => format!("_i::StyleOp::Translate({})", emit_bg_coord(c)),
        StyleOp::TranslateX(c) => format!("_i::StyleOp::TranslateX({})", emit_bg_coord(c)),
        StyleOp::TranslateY(c) => format!("_i::StyleOp::TranslateY({})", emit_bg_coord(c)),
        StyleOp::TranslateZ(v) => format!("_i::StyleOp::TranslateZ({v:?})"),
        StyleOp::Translate3d => String::from("_i::StyleOp::Translate3d"),
        StyleOp::TranslateNone => String::from("_i::StyleOp::TranslateNone"),
        StyleOp::Zoom(v) => format!("_i::StyleOp::Zoom({v:?})"),
        StyleOp::ZoomNormal => String::from("_i::StyleOp::ZoomNormal"),
        StyleOp::TransitionProperty(v) => format!("_i::StyleOp::TransitionProperty(_i::TransitionProperty::{v:?})"),
        StyleOp::TransitionBehavior(v) => format!("_i::StyleOp::TransitionBehavior(_i::TransitionBehavior::{v:?})"),
        StyleOp::TransitionDuration(ms) => format!("_i::StyleOp::TransitionDuration({ms:?})"),
        StyleOp::TransitionDurationInitial => String::from("_i::StyleOp::TransitionDurationInitial"),
        StyleOp::TransitionDelay(ms) => format!("_i::StyleOp::TransitionDelay({ms:?})"),
        StyleOp::TransitionTiming(v) => format!("_i::StyleOp::TransitionTiming(_i::TransitionTiming::{v:?})"),
        StyleOp::TransitionBezierP1(x1, y1) => format!("_i::StyleOp::TransitionBezierP1({x1:?},{y1:?})"),
        StyleOp::TransitionBezierP2(x2, y2) => format!("_i::StyleOp::TransitionBezierP2({x2:?},{y2:?})"),
        StyleOp::TransitionSteps { count, pos } => {
            format!("_i::StyleOp::TransitionSteps{{count:{count},pos:_i::StepPosition::{pos:?}}}")
        }
        StyleOp::Animation(v) => format!("_i::StyleOp::Animation(_i::AnimationPreset::{v:?})"),
        StyleOp::SvgFill(p) => format!("_i::StyleOp::SvgFill({})", emit_svg_paint(p)),
        StyleOp::SvgStroke(p) => format!("_i::StyleOp::SvgStroke({})", emit_svg_paint(p)),
        StyleOp::SvgStrokeWidth { val, is_px } => {
            format!("_i::StyleOp::SvgStrokeWidth{{val:{val:?},is_px:{is_px}}}")
        }
        StyleOp::ForcedColorAdjust(v) => {
            format!("_i::StyleOp::ForcedColorAdjust(_i::ForcedColorAdjust::{v:?})")
        }
        StyleOp::SrOnly(v) => format!("_i::StyleOp::SrOnly({v})"),
        StyleOp::AccentColor(v) => format!("_i::StyleOp::AccentColor({})", emit_accent_color(v)),
        StyleOp::Appearance(v) => format!("_i::StyleOp::Appearance(_i::Appearance::{v:?})"),
        StyleOp::CaretColor(v) => format!("_i::StyleOp::CaretColor({})", emit_caret_color(v)),
        StyleOp::ColorScheme(v) => format!("_i::StyleOp::ColorScheme(_i::ColorScheme::{v:?})"),
        StyleOp::Cursor(v) => format!("_i::StyleOp::Cursor(_i::Cursor::{v:?})"),
        StyleOp::FieldSizing(v) => format!("_i::StyleOp::FieldSizing(_i::FieldSizing::{v:?})"),
        StyleOp::PointerEvents(v) => format!("_i::StyleOp::PointerEvents(_i::PointerEvents::{v:?})"),
        StyleOp::Resize(v) => format!("_i::StyleOp::Resize(_i::Resize::{v:?})"),
        StyleOp::ScrollBehavior(v) => format!("_i::StyleOp::ScrollBehavior(_i::ScrollBehavior::{v:?})"),
        StyleOp::ScrollbarThumb(v) => format!("_i::StyleOp::ScrollbarThumb({})", emit_scrollbar_color_part(v)),
        StyleOp::ScrollbarTrack(v) => format!("_i::StyleOp::ScrollbarTrack({})", emit_scrollbar_color_part(v)),
        StyleOp::ScrollbarColorAuto => String::from("_i::StyleOp::ScrollbarColorAuto"),
        StyleOp::ScrollbarWidth(v) => format!("_i::StyleOp::ScrollbarWidth(_i::ScrollbarWidth::{v:?})"),
        StyleOp::ScrollbarGutter(v) => format!("_i::StyleOp::ScrollbarGutter(_i::ScrollbarGutter::{v:?})"),
        StyleOp::ScrollMargin { mask, px } => format!("_i::StyleOp::ScrollMargin{{mask:{mask},px:{px:?}}}"),
        StyleOp::ScrollPadding { mask, px } => format!("_i::StyleOp::ScrollPadding{{mask:{mask},px:{px:?}}}"),
        StyleOp::ScrollSnapAlign(v) => format!("_i::StyleOp::ScrollSnapAlign(_i::ScrollSnapAlign::{v:?})"),
        StyleOp::ScrollSnapStop(v) => format!("_i::StyleOp::ScrollSnapStop(_i::ScrollSnapStop::{v:?})"),
        StyleOp::ScrollSnapType(v) => format!("_i::StyleOp::ScrollSnapType(_i::ScrollSnapType::{v:?})"),
        StyleOp::ScrollSnapStrictness(v) => format!("_i::StyleOp::ScrollSnapStrictness(_i::ScrollSnapStrictness::{v:?})"),
        StyleOp::TouchAction(v) => format!("_i::StyleOp::TouchAction(_i::TouchAction({}))", v.0),
        StyleOp::UserSelect(v) => format!("_i::StyleOp::UserSelect(_i::UserSelect::{v:?})"),
        StyleOp::WillChange(v) => format!("_i::StyleOp::WillChange(_i::WillChange::{v:?})"),
    }
}

fn emit_variants(entries: &[VariantEntry]) -> String {
    let items: Vec<String> = entries
        .iter()
        .map(|e| format!("_i::VariantEntry{{key:_i::VariantKey({}),op:{}}}", e.key.0, emit_op(e.op)))
        .collect();
    format!("&[{}]", items.join(","))
}

fn emit_compiled_style(s: &IssStyle) -> String {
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
    let variants = s.variants.as_slice();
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
        && variants.is_empty()
    {
        return String::from("::iss::__private_core::TwStyle::EMPTY");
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
            if let Some(v) = l { full_fields.push(format!("layout:{}", emit_cold_layout_val(v))); }
            if let Some(v) = g { full_fields.push(format!("grid:{}", emit_cold_grid(v))); }
            if let Some(v) = b { full_fields.push(format!("bg:{}", emit_cold_bg(v))); }
            if let Some(v) = bo { full_fields.push(format!("border:{}", emit_cold_border(v))); }
            if let Some(v) = e { full_fields.push(format!("effects:{}", emit_cold_effects(v))); }
            if let Some(v) = fi { full_fields.push(format!("filters:{}", emit_cold_filters(v))); }
            if let Some(v) = tr { full_fields.push(format!("transforms:{}", emit_cold_transforms(v))); }
            if let Some(v) = m { full_fields.push(format!("motion:{}", emit_cold_motion(v))); }
            if let Some(v) = ia { full_fields.push(format!("interactivity:{}", emit_cold_interactivity(v))); }
            if full_fields.len() == 9 {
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
    if !variants.is_empty() {
        fields.push(format!("variants:{}", emit_variants(variants)));
    }
    if !s.hot.features.is_none() {
        fields.push(format!("features:_i::FeatureFlags({})", s.hot.features.0));
    }

    let body = if fields.len() == 5 {
        format!("_i::CompiledStyle{{{}}}", fields.join(","))
    } else {
        format!("_i::CompiledStyle{{{},.._i::CompiledStyle::EMPTY}}", fields.join(","))
    };
    format!(
        "{{use ::iss::__private_core as _i;const S:_i::CompiledStyle={body};_i::TwStyle(&S)}}"
    )
}
