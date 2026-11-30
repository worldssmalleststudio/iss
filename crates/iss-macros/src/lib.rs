//! Zero-dependency compile-time `tw!("...")` procedural macro for ISS.
//!
//! Pre-folds the entire base Tailwind cascade at compile time, emits a minimal `.rodata`
//! [`iss_core::CompiledStyle`] containing ONLY non-default fields and sparse [`iss_core::VariantEntry`]
//! ops, and evaluates to an 8-byte `Copy` [`iss_core::TwStyle`] handle.

use proc_macro::{TokenStream, TokenTree};

use iss_core::{
    parse_classes, AspectRatio, BgCoord, BgSize, BgSizeDim, ColdBackground, ColdBorderOutline,
    ColdLayout, ColdTextStrings, ColdTypography, Columns, CompactGridTrack, DecorationColor,
    FontStretch, FontWeight, GridLine, GridTemplate, GridTrack, GridTrackBound, HotStyle, IssColor,
    IssLength, IssOffset, IssStyle, LetterSpacing, LineClamp, LineHeight, OptF32, OutlineColor,
    StyleOp, TextDecorationThickness, TextUnderlineOffset, VariantEntry, VerticalAlign, ZIndex,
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
        Err(err) => return compile_error_tokens(&format!("tw! error: {err}")),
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
    let mut f: Vec<String> = Vec::new();
    if !s.font_family_custom.is_empty() { f.push(format!("font_family_custom:_i::InlineStr::from_str({:?})", s.font_family_custom.as_str())); }
    if !s.font_feature_settings.is_empty() { f.push(format!("font_feature_settings:_i::InlineStr::from_str({:?})", s.font_feature_settings.as_str())); }
    if !s.list_style_type_custom.is_empty() { f.push(format!("list_style_type_custom:_i::InlineStr::from_str({:?})", s.list_style_type_custom.as_str())); }
    if !s.list_style_image_custom.is_empty() { f.push(format!("list_style_image_custom:_i::InlineStr::from_str({:?})", s.list_style_image_custom.as_str())); }
    if !s.content_str.is_empty() { f.push(format!("content_str:_i::InlineStr::from_str({:?})", s.content_str.as_str())); }

    format!("_i::ColdTextStrings{{{},.._i::ColdTextStrings::EMPTY}}", f.join(","))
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

fn emit_bg_size(s: BgSize) -> String {
    match s {
        BgSize::Auto => String::from("_i::BgSize::Auto"),
        BgSize::Cover => String::from("_i::BgSize::Cover"),
        BgSize::Contain => String::from("_i::BgSize::Contain"),
        BgSize::Custom(w, h) => {
            format!("_i::BgSize::Custom({},{})", emit_bg_size_dim(w), emit_bg_size_dim(h))
        }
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
    if let Some(v) = b.attachment { f.push(format!("attachment:Some(_i::BgAttachment::{v:?})")); }
    if let Some(v) = b.clip { f.push(format!("clip:Some(_i::BgClip::{v:?})")); }
    if let Some(v) = b.origin { f.push(format!("origin:Some(_i::BgOrigin::{v:?})")); }
    if let Some(v) = b.color_keyword { f.push(format!("color_keyword:Some(_i::BgColorKeyword::{v:?})")); }
    if let Some(v) = b.position_x { f.push(format!("position_x:Some({})", emit_bg_coord(v))); }
    if let Some(v) = b.position_y { f.push(format!("position_y:Some({})", emit_bg_coord(v))); }
    if let Some(v) = b.repeat { f.push(format!("repeat:Some(_i::BgRepeat::{v:?})")); }
    if let Some(v) = b.size { f.push(format!("size:Some({})", emit_bg_size(v))); }
    if let Some(v) = b.image_kind { f.push(format!("image_kind:Some(_i::BgImageKind::{v:?})")); }
    if let Some(v) = b.linear_dir { f.push(format!("linear_dir:Some(_i::GradientDirection::{v:?})")); }
    if b.angle_deg.is_some() { f.push(format!("angle_deg:{}", emit_opt_f32(b.angle_deg))); }
    if let Some(v) = b.radial_shape { f.push(format!("radial_shape:Some(_i::RadialShape::{v:?})")); }
    if let Some(v) = b.radial_extent { f.push(format!("radial_extent:Some(_i::RadialExtent::{v:?})")); }
    if let Some(v) = b.grad_at_x { f.push(format!("grad_at_x:Some({})", emit_bg_coord(v))); }
    if let Some(v) = b.grad_at_y { f.push(format!("grad_at_y:Some({})", emit_bg_coord(v))); }
    if let Some(v) = b.interp { f.push(format!("interp:Some(_i::GradientInterp::{v:?})")); }
    if let Some(v) = b.from_color { f.push(format!("from_color:Some({})", emit_color(v))); }
    if b.from_pos.is_some() { f.push(format!("from_pos:{}", emit_opt_f32(b.from_pos))); }
    if let Some(v) = b.via_color { f.push(format!("via_color:Some({})", emit_color(v))); }
    if b.via_pos.is_some() { f.push(format!("via_pos:{}", emit_opt_f32(b.via_pos))); }
    if let Some(v) = b.to_color { f.push(format!("to_color:Some({})", emit_color(v))); }
    if b.to_pos.is_some() { f.push(format!("to_pos:{}", emit_opt_f32(b.to_pos))); }
    if !b.arbitrary_image.is_empty() {
        f.push(format!(
            "arbitrary_image:_i::InlineStr::from_str({:?})",
            b.arbitrary_image.as_str()
        ));
    }
    if f.is_empty() {
        String::from("_i::ColdBackground::EMPTY")
    } else {
        format!("_i::ColdBackground{{{},.._i::ColdBackground::EMPTY}}", f.join(","))
    }
}

fn emit_cold_border(b: &ColdBorderOutline) -> String {
    let mut f: Vec<String> = Vec::new();
    if b.has_per_side_colors() {
        let items: Vec<String> = b
            .side_colors
            .iter()
            .map(|c| match c {
                Some(col) => format!("Some({})", emit_color(*col)),
                None => String::from("None"),
            })
            .collect();
        f.push(format!("side_colors:[{}]", items.join(",")));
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
    if c.space_x.is_some() { f.push(format!("space_x:{}", emit_opt_f32(c.space_x))); }
    if c.space_y.is_some() { f.push(format!("space_y:{}", emit_opt_f32(c.space_y))); }
    if c.space_x_reverse { f.push(String::from("space_x_reverse:true")); }
    if c.space_y_reverse { f.push(String::from("space_y_reverse:true")); }
    if let Some(v) = c.aspect_ratio { f.push(format!("aspect_ratio:Some({})", emit_aspect_ratio(v))); }
    if let Some(v) = c.columns { f.push(format!("columns:Some({})", emit_columns(v))); }
    if let Some(v) = c.break_before { f.push(format!("break_before:Some(_i::BreakEdge::{v:?})")); }
    if let Some(v) = c.break_after { f.push(format!("break_after:Some(_i::BreakEdge::{v:?})")); }
    if let Some(v) = c.break_inside { f.push(format!("break_inside:Some(_i::BreakInside::{v:?})")); }
    if let Some(v) = c.box_decoration_break { f.push(format!("box_decoration_break:Some(_i::BoxDecorationBreak::{v:?})")); }
    if let Some(v) = c.box_sizing { f.push(format!("box_sizing:Some(_i::BoxSizing::{v:?})")); }
    if let Some(v) = c.visibility { f.push(format!("visibility:Some(_i::Visibility::{v:?})")); }
    if let Some(v) = c.isolation { f.push(format!("isolation:Some(_i::Isolation::{v:?})")); }
    if let Some(v) = c.overscroll_x { f.push(format!("overscroll_x:Some(_i::OverscrollBehavior::{v:?})")); }
    if let Some(v) = c.overscroll_y { f.push(format!("overscroll_y:Some(_i::OverscrollBehavior::{v:?})")); }
    if let Some(v) = c.float { f.push(format!("float:Some(_i::Float::{v:?})")); }
    if let Some(v) = c.clear { f.push(format!("clear:Some(_i::Clear::{v:?})")); }
    if let Some(v) = c.object_fit { f.push(format!("object_fit:Some(_i::ObjectFit::{v:?})")); }
    if let Some(v) = c.object_position { f.push(format!("object_position:Some(_i::ObjectPosition::{v:?})")); }
    if let Some(v) = c.flex_basis { f.push(format!("flex_basis:Some({})", emit_length(v))); }
    if c.flex_grow.is_some() { f.push(format!("flex_grow:{}", emit_opt_f32(c.flex_grow))); }
    if c.flex_shrink.is_some() { f.push(format!("flex_shrink:{}", emit_opt_f32(c.flex_shrink))); }
    if let Some(v) = c.order { f.push(format!("order:Some({v})")); }
    if let Some(v) = c.grid_template_columns { f.push(format!("grid_template_columns:Some({})", emit_grid_template(v))); }
    if let Some(v) = c.grid_template_rows { f.push(format!("grid_template_rows:Some({})", emit_grid_template(v))); }
    if let Some(v) = c.grid_col_start { f.push(format!("grid_col_start:Some({})", emit_grid_line(v))); }
    if let Some(v) = c.grid_col_end { f.push(format!("grid_col_end:Some({})", emit_grid_line(v))); }
    if let Some(v) = c.grid_row_start { f.push(format!("grid_row_start:Some({})", emit_grid_line(v))); }
    if let Some(v) = c.grid_row_end { f.push(format!("grid_row_end:Some({})", emit_grid_line(v))); }
    if let Some(v) = c.grid_auto_flow { f.push(format!("grid_auto_flow:Some(_i::GridAutoFlow::{v:?})")); }
    if let Some(v) = c.grid_auto_columns { f.push(format!("grid_auto_columns:Some({})", emit_grid_track(v))); }
    if let Some(v) = c.grid_auto_rows { f.push(format!("grid_auto_rows:Some({})", emit_grid_track(v))); }
    if let Some(v) = c.pos_top { f.push(format!("pos_top:Some({})", emit_offset(v))); }
    if let Some(v) = c.pos_right { f.push(format!("pos_right:Some({})", emit_offset(v))); }
    if let Some(v) = c.pos_bottom { f.push(format!("pos_bottom:Some({})", emit_offset(v))); }
    if let Some(v) = c.pos_left { f.push(format!("pos_left:Some({})", emit_offset(v))); }
    if let Some(v) = c.z_index { f.push(format!("z_index:Some({})", emit_z_index(v))); }
    if c.ring_width.is_some() { f.push(format!("ring_width:{}", emit_opt_f32(c.ring_width))); }
    if let Some(v) = c.ring_color { f.push(format!("ring_color:Some({})", emit_color(v))); }
    if c.divide_x.is_some() { f.push(format!("divide_x:{}", emit_opt_f32(c.divide_x))); }
    if c.divide_y.is_some() { f.push(format!("divide_y:{}", emit_opt_f32(c.divide_y))); }
    if let Some(v) = c.divide_color { f.push(format!("divide_color:Some({})", emit_color(v))); }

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
        StyleOp::BgFromPos(p) => format!("_i::StyleOp::BgFromPos({p:?})"),
        StyleOp::BgViaColor(c) => format!("_i::StyleOp::BgViaColor({})", emit_color(c)),
        StyleOp::BgViaPos(p) => format!("_i::StyleOp::BgViaPos({p:?})"),
        StyleOp::BgViaNone => String::from("_i::StyleOp::BgViaNone"),
        StyleOp::BgToColor(c) => format!("_i::StyleOp::BgToColor({})", emit_color(c)),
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
    let bg_opt = s.cold.bg_ref().filter(|b| !b.is_empty());
    let border_opt = s.cold.border_ref().filter(|b| !b.is_empty());
    let typo_opt = s.typo.as_ref().filter(|t| !t.is_empty());
    let strs_opt = s.typo.strings_ref().filter(|st| !st.is_empty());
    let variants = s.variants.as_slice();
    if s.hot == HotStyle::EMPTY
        && cold_opt.is_none()
        && bg_opt.is_none()
        && border_opt.is_none()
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
    match (cold_opt, bg_opt, border_opt) {
        (None, None, None) => {}
        (Some(c), None, None) => {
            fields.push(format!("cold:_i::StaticCold::Layout(&{})", emit_cold_layout_val(c)));
        }
        (None, Some(b), None) => {
            fields.push(format!("cold:_i::StaticCold::Bg(&{})", emit_cold_bg(b)));
        }
        (None, None, Some(bo)) => {
            fields.push(format!("cold:_i::StaticCold::Border(&{})", emit_cold_border(bo)));
        }
        (l, b, bo) => {
            let l_expr = l.map_or_else(|| String::from("_i::ColdLayout::EMPTY"), emit_cold_layout_val);
            let b_expr = b.map_or_else(|| String::from("_i::ColdBackground::EMPTY"), emit_cold_bg);
            let bo_expr = bo.map_or_else(|| String::from("_i::ColdBorderOutline::EMPTY"), emit_cold_border);
            fields.push(format!(
                "cold:_i::StaticCold::Full(&_i::ColdFull{{layout:{l_expr},bg:{b_expr},border:{bo_expr}}})"
            ));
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

    format!(
        "{{use ::iss::__private_core as _i;const S:_i::CompiledStyle=_i::CompiledStyle{{{},.._i::CompiledStyle::EMPTY}};_i::TwStyle(&S)}}",
        fields.join(",")
    )
}
