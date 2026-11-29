//! Zero-dependency compile-time `tw!("...")` procedural macro for ISS.

use proc_macro::{TokenStream, TokenTree};

use iss_core::{
    parse_classes, AlignContent, AlignItems, AlignSelf, AspectRatio, BoxDecorationBreak, BoxSizing,
    BreakEdge, BreakInside, Clear, Columns, Display, FlexDirection, FlexWrap, Float, FontFamily,
    FontWeight, GridAutoFlow, GridLine, GridTemplate, GridTrack, GridTrackBound, Isolation,
    IssColor, IssLength, IssOffset, IssStyle, JustifyContent, JustifyItems, JustifySelf,
    LineHeight, ObjectFit, ObjectPosition, Overflow, OverscrollBehavior, Position, ShadowPreset,
    StateStyle, StylePatch, TextAlign, Visibility, ZIndex,
};

/// Parses and validates Tailwind CSS v4 utility classes at **compile time**, expanding
/// directly into a zero-cost `iss::IssStyle` value with zero runtime parsing.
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

    emit_style(&style)
        .parse()
        .expect("generated IssStyle tokens must be valid Rust")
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

fn emit_opt_f32(v: Option<f32>) -> String {
    match v {
        Some(x) => format!("Some({x:?}_f32)"),
        None => String::from("None"),
    }
}

fn emit_opt_z_index(v: Option<ZIndex>) -> String {
    match v {
        None => String::from("None"),
        Some(ZIndex::Auto) => String::from("Some(::iss::__private_core::ZIndex::Auto)"),
        Some(ZIndex::Value(x)) => {
            format!("Some(::iss::__private_core::ZIndex::Value({x}_i16))")
        }
    }
}

fn emit_opt_offset(o: Option<IssOffset>) -> String {
    match o {
        None => String::from("None"),
        Some(IssOffset::Px(px)) => {
            format!("Some(::iss::__private_core::IssOffset::Px({px:?}_f32))")
        }
        Some(IssOffset::Fraction(n, d)) => {
            format!("Some(::iss::__private_core::IssOffset::Fraction({n}_i16, {d}_u16))")
        }
        Some(IssOffset::Auto) => String::from("Some(::iss::__private_core::IssOffset::Auto)"),
    }
}

fn emit_opt_bool(v: Option<bool>) -> &'static str {
    match v {
        Some(true) => "Some(true)",
        Some(false) => "Some(false)",
        None => "None",
    }
}

fn emit_opt_f32_arr4(v: Option<[f32; 4]>) -> String {
    match v {
        Some([a, b, c, d]) => format!("Some([{a:?}_f32, {b:?}_f32, {c:?}_f32, {d:?}_f32])"),
        None => String::from("None"),
    }
}

fn emit_opt_f32_arr4_opts(v: [Option<f32>; 4]) -> String {
    format!(
        "[{}, {}, {}, {}]",
        emit_opt_f32(v[0]),
        emit_opt_f32(v[1]),
        emit_opt_f32(v[2]),
        emit_opt_f32(v[3]),
    )
}

fn emit_color(c: IssColor) -> String {
    format!(
        "::iss::__private_core::IssColor {{ r: {}, g: {}, b: {}, a: {} }}",
        c.r, c.g, c.b, c.a
    )
}

fn emit_opt_color(c: Option<IssColor>) -> String {
    match c {
        Some(v) => format!("Some({})", emit_color(v)),
        None => String::from("None"),
    }
}

fn emit_opt_i32(v: Option<i32>) -> String {
    match v {
        Some(x) => format!("Some({x}_i32)"),
        None => String::from("None"),
    }
}

fn emit_opt_length(len: Option<IssLength>) -> String {
    match len {
        None => String::from("None"),
        Some(IssLength::Px(px)) => {
            format!("Some(::iss::__private_core::IssLength::Px({px:?}_f32))")
        }
        Some(IssLength::Full) => String::from("Some(::iss::__private_core::IssLength::Full)"),
        Some(IssLength::Auto) => String::from("Some(::iss::__private_core::IssLength::Auto)"),
        Some(IssLength::Fraction(n, d)) => {
            format!("Some(::iss::__private_core::IssLength::Fraction({n}, {d}))")
        }
        Some(IssLength::Percent(p)) => {
            format!("Some(::iss::__private_core::IssLength::Percent({p:?}_f32))")
        }
    }
}

fn emit_opt_flex_dir(d: Option<FlexDirection>) -> &'static str {
    match d {
        None => "None",
        Some(FlexDirection::Row) => "Some(::iss::__private_core::FlexDirection::Row)",
        Some(FlexDirection::RowReverse) => {
            "Some(::iss::__private_core::FlexDirection::RowReverse)"
        }
        Some(FlexDirection::Col) => "Some(::iss::__private_core::FlexDirection::Col)",
        Some(FlexDirection::ColReverse) => {
            "Some(::iss::__private_core::FlexDirection::ColReverse)"
        }
    }
}

fn emit_opt_flex_wrap(w: Option<FlexWrap>) -> &'static str {
    match w {
        None => "None",
        Some(FlexWrap::Nowrap) => "Some(::iss::__private_core::FlexWrap::Nowrap)",
        Some(FlexWrap::Wrap) => "Some(::iss::__private_core::FlexWrap::Wrap)",
        Some(FlexWrap::WrapReverse) => "Some(::iss::__private_core::FlexWrap::WrapReverse)",
    }
}

fn emit_grid_track_bound(b: GridTrackBound) -> String {
    match b {
        GridTrackBound::Auto => String::from("::iss::__private_core::GridTrackBound::Auto"),
        GridTrackBound::MinContent => {
            String::from("::iss::__private_core::GridTrackBound::MinContent")
        }
        GridTrackBound::MaxContent => {
            String::from("::iss::__private_core::GridTrackBound::MaxContent")
        }
        GridTrackBound::Px(v) => {
            format!("::iss::__private_core::GridTrackBound::Px({v:?}_f32)")
        }
        GridTrackBound::Percent(p) => {
            format!("::iss::__private_core::GridTrackBound::Percent({p:?}_f32)")
        }
        GridTrackBound::Fr(f) => {
            format!("::iss::__private_core::GridTrackBound::Fr({f:?}_f32)")
        }
    }
}

fn emit_grid_track(t: GridTrack) -> String {
    match t {
        GridTrack::Auto => String::from("::iss::__private_core::GridTrack::Auto"),
        GridTrack::MinContent => String::from("::iss::__private_core::GridTrack::MinContent"),
        GridTrack::MaxContent => String::from("::iss::__private_core::GridTrack::MaxContent"),
        GridTrack::Px(v) => format!("::iss::__private_core::GridTrack::Px({v:?}_f32)"),
        GridTrack::Percent(p) => format!("::iss::__private_core::GridTrack::Percent({p:?}_f32)"),
        GridTrack::Fr(f) => format!("::iss::__private_core::GridTrack::Fr({f:?}_f32)"),
        GridTrack::MinMax(a, b) => format!(
            "::iss::__private_core::GridTrack::MinMax({}, {})",
            emit_grid_track_bound(a),
            emit_grid_track_bound(b)
        ),
    }
}

fn emit_opt_grid_track(t: Option<GridTrack>) -> String {
    match t {
        None => String::from("None"),
        Some(v) => format!("Some({})", emit_grid_track(v)),
    }
}

fn emit_opt_grid_template(tpl: Option<GridTemplate>) -> String {
    match tpl {
        None => String::from("None"),
        Some(GridTemplate::None) => {
            String::from("Some(::iss::__private_core::GridTemplate::None)")
        }
        Some(GridTemplate::Subgrid) => {
            String::from("Some(::iss::__private_core::GridTemplate::Subgrid)")
        }
        Some(GridTemplate::RepeatEqual(n)) => {
            format!("Some(::iss::__private_core::GridTemplate::RepeatEqual({n}_u8))")
        }
        Some(tpl @ GridTemplate::Tracks { .. }) => {
            let items: Vec<String> = (0..tpl.track_count())
                .filter_map(|i| tpl.track_at(i))
                .map(emit_grid_track)
                .collect();
            format!(
                "Some(::iss::__private_core::GridTemplate::from_tracks(&[{}]))",
                items.join(", ")
            )
        }
    }
}

fn emit_opt_grid_line(line: Option<GridLine>) -> String {
    match line {
        None => String::from("None"),
        Some(GridLine::Auto) => String::from("Some(::iss::__private_core::GridLine::Auto)"),
        Some(GridLine::Line(n)) => {
            format!("Some(::iss::__private_core::GridLine::Line({n}_i16))")
        }
        Some(GridLine::Span(n)) => {
            format!("Some(::iss::__private_core::GridLine::Span({n}_u16))")
        }
    }
}

fn emit_opt_grid_auto_flow(flow: Option<GridAutoFlow>) -> &'static str {
    match flow {
        None => "None",
        Some(GridAutoFlow::Row) => "Some(::iss::__private_core::GridAutoFlow::Row)",
        Some(GridAutoFlow::Col) => "Some(::iss::__private_core::GridAutoFlow::Col)",
        Some(GridAutoFlow::Dense) => "Some(::iss::__private_core::GridAutoFlow::Dense)",
        Some(GridAutoFlow::RowDense) => "Some(::iss::__private_core::GridAutoFlow::RowDense)",
        Some(GridAutoFlow::ColDense) => "Some(::iss::__private_core::GridAutoFlow::ColDense)",
    }
}

fn emit_opt_align(a: Option<AlignItems>) -> &'static str {
    match a {
        None => "None",
        Some(AlignItems::Start) => "Some(::iss::__private_core::AlignItems::Start)",
        Some(AlignItems::End) => "Some(::iss::__private_core::AlignItems::End)",
        Some(AlignItems::Center) => "Some(::iss::__private_core::AlignItems::Center)",
        Some(AlignItems::Baseline) => "Some(::iss::__private_core::AlignItems::Baseline)",
        Some(AlignItems::Stretch) => "Some(::iss::__private_core::AlignItems::Stretch)",
    }
}

fn emit_opt_align_self(a: Option<AlignSelf>) -> &'static str {
    match a {
        None => "None",
        Some(AlignSelf::Auto) => "Some(::iss::__private_core::AlignSelf::Auto)",
        Some(AlignSelf::Start) => "Some(::iss::__private_core::AlignSelf::Start)",
        Some(AlignSelf::End) => "Some(::iss::__private_core::AlignSelf::End)",
        Some(AlignSelf::Center) => "Some(::iss::__private_core::AlignSelf::Center)",
        Some(AlignSelf::Stretch) => "Some(::iss::__private_core::AlignSelf::Stretch)",
        Some(AlignSelf::Baseline) => "Some(::iss::__private_core::AlignSelf::Baseline)",
    }
}

fn emit_opt_align_content(a: Option<AlignContent>) -> &'static str {
    match a {
        None => "None",
        Some(AlignContent::Normal) => "Some(::iss::__private_core::AlignContent::Normal)",
        Some(AlignContent::Center) => "Some(::iss::__private_core::AlignContent::Center)",
        Some(AlignContent::Start) => "Some(::iss::__private_core::AlignContent::Start)",
        Some(AlignContent::End) => "Some(::iss::__private_core::AlignContent::End)",
        Some(AlignContent::Between) => "Some(::iss::__private_core::AlignContent::Between)",
        Some(AlignContent::Around) => "Some(::iss::__private_core::AlignContent::Around)",
        Some(AlignContent::Evenly) => "Some(::iss::__private_core::AlignContent::Evenly)",
        Some(AlignContent::Stretch) => "Some(::iss::__private_core::AlignContent::Stretch)",
        Some(AlignContent::Baseline) => "Some(::iss::__private_core::AlignContent::Baseline)",
    }
}

fn emit_opt_justify(j: Option<JustifyContent>) -> &'static str {
    match j {
        None => "None",
        Some(JustifyContent::Normal) => "Some(::iss::__private_core::JustifyContent::Normal)",
        Some(JustifyContent::Start) => "Some(::iss::__private_core::JustifyContent::Start)",
        Some(JustifyContent::End) => "Some(::iss::__private_core::JustifyContent::End)",
        Some(JustifyContent::Center) => "Some(::iss::__private_core::JustifyContent::Center)",
        Some(JustifyContent::Between) => "Some(::iss::__private_core::JustifyContent::Between)",
        Some(JustifyContent::Around) => "Some(::iss::__private_core::JustifyContent::Around)",
        Some(JustifyContent::Evenly) => "Some(::iss::__private_core::JustifyContent::Evenly)",
        Some(JustifyContent::Stretch) => "Some(::iss::__private_core::JustifyContent::Stretch)",
    }
}

fn emit_opt_justify_items(j: Option<JustifyItems>) -> &'static str {
    match j {
        None => "None",
        Some(JustifyItems::Start) => "Some(::iss::__private_core::JustifyItems::Start)",
        Some(JustifyItems::End) => "Some(::iss::__private_core::JustifyItems::End)",
        Some(JustifyItems::Center) => "Some(::iss::__private_core::JustifyItems::Center)",
        Some(JustifyItems::Stretch) => "Some(::iss::__private_core::JustifyItems::Stretch)",
        Some(JustifyItems::Normal) => "Some(::iss::__private_core::JustifyItems::Normal)",
    }
}

fn emit_opt_justify_self(j: Option<JustifySelf>) -> &'static str {
    match j {
        None => "None",
        Some(JustifySelf::Auto) => "Some(::iss::__private_core::JustifySelf::Auto)",
        Some(JustifySelf::Start) => "Some(::iss::__private_core::JustifySelf::Start)",
        Some(JustifySelf::End) => "Some(::iss::__private_core::JustifySelf::End)",
        Some(JustifySelf::Center) => "Some(::iss::__private_core::JustifySelf::Center)",
        Some(JustifySelf::Stretch) => "Some(::iss::__private_core::JustifySelf::Stretch)",
    }
}

fn emit_opt_overflow(o: Option<Overflow>) -> &'static str {
    match o {
        None => "None",
        Some(Overflow::Visible) => "Some(::iss::__private_core::Overflow::Visible)",
        Some(Overflow::Hidden) => "Some(::iss::__private_core::Overflow::Hidden)",
        Some(Overflow::Clip) => "Some(::iss::__private_core::Overflow::Clip)",
        Some(Overflow::Auto) => "Some(::iss::__private_core::Overflow::Auto)",
        Some(Overflow::Scroll) => "Some(::iss::__private_core::Overflow::Scroll)",
    }
}

fn emit_opt_overscroll(o: Option<OverscrollBehavior>) -> &'static str {
    match o {
        None => "None",
        Some(OverscrollBehavior::Auto) => {
            "Some(::iss::__private_core::OverscrollBehavior::Auto)"
        }
        Some(OverscrollBehavior::Contain) => {
            "Some(::iss::__private_core::OverscrollBehavior::Contain)"
        }
        Some(OverscrollBehavior::None) => {
            "Some(::iss::__private_core::OverscrollBehavior::None)"
        }
    }
}

fn emit_opt_box_sizing(b: Option<BoxSizing>) -> &'static str {
    match b {
        None => "None",
        Some(BoxSizing::Border) => "Some(::iss::__private_core::BoxSizing::Border)",
        Some(BoxSizing::Content) => "Some(::iss::__private_core::BoxSizing::Content)",
    }
}

fn emit_opt_display(d: Option<Display>) -> &'static str {
    match d {
        None => "None",
        Some(Display::Block) => "Some(::iss::__private_core::Display::Block)",
        Some(Display::InlineBlock) => "Some(::iss::__private_core::Display::InlineBlock)",
        Some(Display::Inline) => "Some(::iss::__private_core::Display::Inline)",
        Some(Display::Flex) => "Some(::iss::__private_core::Display::Flex)",
        Some(Display::InlineFlex) => "Some(::iss::__private_core::Display::InlineFlex)",
        Some(Display::Grid) => "Some(::iss::__private_core::Display::Grid)",
        Some(Display::InlineGrid) => "Some(::iss::__private_core::Display::InlineGrid)",
        Some(Display::Contents) => "Some(::iss::__private_core::Display::Contents)",
        Some(Display::None) => "Some(::iss::__private_core::Display::None)",
    }
}

fn emit_opt_visibility(v: Option<Visibility>) -> &'static str {
    match v {
        None => "None",
        Some(Visibility::Visible) => "Some(::iss::__private_core::Visibility::Visible)",
        Some(Visibility::Hidden) => "Some(::iss::__private_core::Visibility::Hidden)",
        Some(Visibility::Collapse) => "Some(::iss::__private_core::Visibility::Collapse)",
    }
}

fn emit_opt_float(f: Option<Float>) -> &'static str {
    match f {
        None => "None",
        Some(Float::None) => "Some(::iss::__private_core::Float::None)",
        Some(Float::Left) => "Some(::iss::__private_core::Float::Left)",
        Some(Float::Right) => "Some(::iss::__private_core::Float::Right)",
        Some(Float::Start) => "Some(::iss::__private_core::Float::Start)",
        Some(Float::End) => "Some(::iss::__private_core::Float::End)",
    }
}

fn emit_opt_clear(c: Option<Clear>) -> &'static str {
    match c {
        None => "None",
        Some(Clear::None) => "Some(::iss::__private_core::Clear::None)",
        Some(Clear::Left) => "Some(::iss::__private_core::Clear::Left)",
        Some(Clear::Right) => "Some(::iss::__private_core::Clear::Right)",
        Some(Clear::Both) => "Some(::iss::__private_core::Clear::Both)",
        Some(Clear::Start) => "Some(::iss::__private_core::Clear::Start)",
        Some(Clear::End) => "Some(::iss::__private_core::Clear::End)",
    }
}

fn emit_opt_isolation(i: Option<Isolation>) -> &'static str {
    match i {
        None => "None",
        Some(Isolation::Auto) => "Some(::iss::__private_core::Isolation::Auto)",
        Some(Isolation::Isolate) => "Some(::iss::__private_core::Isolation::Isolate)",
    }
}

fn emit_opt_object_fit(f: Option<ObjectFit>) -> &'static str {
    match f {
        None => "None",
        Some(ObjectFit::Contain) => "Some(::iss::__private_core::ObjectFit::Contain)",
        Some(ObjectFit::Cover) => "Some(::iss::__private_core::ObjectFit::Cover)",
        Some(ObjectFit::Fill) => "Some(::iss::__private_core::ObjectFit::Fill)",
        Some(ObjectFit::None) => "Some(::iss::__private_core::ObjectFit::None)",
        Some(ObjectFit::ScaleDown) => "Some(::iss::__private_core::ObjectFit::ScaleDown)",
    }
}

fn emit_opt_object_position(p: Option<ObjectPosition>) -> &'static str {
    match p {
        None => "None",
        Some(ObjectPosition::Center) => "Some(::iss::__private_core::ObjectPosition::Center)",
        Some(ObjectPosition::Top) => "Some(::iss::__private_core::ObjectPosition::Top)",
        Some(ObjectPosition::Bottom) => "Some(::iss::__private_core::ObjectPosition::Bottom)",
        Some(ObjectPosition::Left) => "Some(::iss::__private_core::ObjectPosition::Left)",
        Some(ObjectPosition::Right) => "Some(::iss::__private_core::ObjectPosition::Right)",
        Some(ObjectPosition::TopLeft) => "Some(::iss::__private_core::ObjectPosition::TopLeft)",
        Some(ObjectPosition::TopRight) => "Some(::iss::__private_core::ObjectPosition::TopRight)",
        Some(ObjectPosition::BottomLeft) => {
            "Some(::iss::__private_core::ObjectPosition::BottomLeft)"
        }
        Some(ObjectPosition::BottomRight) => {
            "Some(::iss::__private_core::ObjectPosition::BottomRight)"
        }
    }
}

fn emit_opt_position(p: Option<Position>) -> &'static str {
    match p {
        None => "None",
        Some(Position::Static) => "Some(::iss::__private_core::Position::Static)",
        Some(Position::Relative) => "Some(::iss::__private_core::Position::Relative)",
        Some(Position::Absolute) => "Some(::iss::__private_core::Position::Absolute)",
        Some(Position::Fixed) => "Some(::iss::__private_core::Position::Fixed)",
        Some(Position::Sticky) => "Some(::iss::__private_core::Position::Sticky)",
    }
}

fn emit_opt_aspect_ratio(ar: Option<AspectRatio>) -> String {
    match ar {
        None => String::from("None"),
        Some(AspectRatio::Auto) => String::from("Some(::iss::__private_core::AspectRatio::Auto)"),
        Some(AspectRatio::Ratio(w, h)) => {
            format!("Some(::iss::__private_core::AspectRatio::Ratio({w:?}_f32, {h:?}_f32))")
        }
    }
}

fn emit_opt_columns(c: Option<Columns>) -> String {
    match c {
        None => String::from("None"),
        Some(Columns::Auto) => String::from("Some(::iss::__private_core::Columns::Auto)"),
        Some(Columns::Count(n)) => {
            format!("Some(::iss::__private_core::Columns::Count({n}_u16))")
        }
        Some(Columns::Width(px)) => {
            format!("Some(::iss::__private_core::Columns::Width({px:?}_f32))")
        }
    }
}

fn emit_opt_break_edge(b: Option<BreakEdge>) -> &'static str {
    match b {
        None => "None",
        Some(BreakEdge::Auto) => "Some(::iss::__private_core::BreakEdge::Auto)",
        Some(BreakEdge::Avoid) => "Some(::iss::__private_core::BreakEdge::Avoid)",
        Some(BreakEdge::All) => "Some(::iss::__private_core::BreakEdge::All)",
        Some(BreakEdge::AvoidPage) => "Some(::iss::__private_core::BreakEdge::AvoidPage)",
        Some(BreakEdge::Page) => "Some(::iss::__private_core::BreakEdge::Page)",
        Some(BreakEdge::Left) => "Some(::iss::__private_core::BreakEdge::Left)",
        Some(BreakEdge::Right) => "Some(::iss::__private_core::BreakEdge::Right)",
        Some(BreakEdge::Column) => "Some(::iss::__private_core::BreakEdge::Column)",
    }
}

fn emit_opt_break_inside(b: Option<BreakInside>) -> &'static str {
    match b {
        None => "None",
        Some(BreakInside::Auto) => "Some(::iss::__private_core::BreakInside::Auto)",
        Some(BreakInside::Avoid) => "Some(::iss::__private_core::BreakInside::Avoid)",
        Some(BreakInside::AvoidPage) => "Some(::iss::__private_core::BreakInside::AvoidPage)",
        Some(BreakInside::AvoidColumn) => "Some(::iss::__private_core::BreakInside::AvoidColumn)",
    }
}

fn emit_opt_box_decoration_break(b: Option<BoxDecorationBreak>) -> &'static str {
    match b {
        None => "None",
        Some(BoxDecorationBreak::Clone) => {
            "Some(::iss::__private_core::BoxDecorationBreak::Clone)"
        }
        Some(BoxDecorationBreak::Slice) => {
            "Some(::iss::__private_core::BoxDecorationBreak::Slice)"
        }
    }
}

fn emit_opt_line_height(lh: Option<LineHeight>) -> String {
    match lh {
        None => String::from("None"),
        Some(LineHeight::Relative(r)) => {
            format!("Some(::iss::__private_core::LineHeight::Relative({r:?}_f32))")
        }
        Some(LineHeight::Absolute(px)) => {
            format!("Some(::iss::__private_core::LineHeight::Absolute({px:?}_f32))")
        }
    }
}

fn emit_opt_font_weight(w: Option<FontWeight>) -> &'static str {
    match w {
        None => "None",
        Some(FontWeight::Normal) => "Some(::iss::__private_core::FontWeight::Normal)",
        Some(FontWeight::Medium) => "Some(::iss::__private_core::FontWeight::Medium)",
        Some(FontWeight::Semibold) => "Some(::iss::__private_core::FontWeight::Semibold)",
        Some(FontWeight::Bold) => "Some(::iss::__private_core::FontWeight::Bold)",
    }
}

fn emit_opt_font_family(f: Option<FontFamily>) -> &'static str {
    match f {
        None => "None",
        Some(FontFamily::Sans) => "Some(::iss::__private_core::FontFamily::Sans)",
        Some(FontFamily::Mono) => "Some(::iss::__private_core::FontFamily::Mono)",
    }
}

fn emit_opt_text_align(a: Option<TextAlign>) -> &'static str {
    match a {
        None => "None",
        Some(TextAlign::Left) => "Some(::iss::__private_core::TextAlign::Left)",
        Some(TextAlign::Center) => "Some(::iss::__private_core::TextAlign::Center)",
        Some(TextAlign::Right) => "Some(::iss::__private_core::TextAlign::Right)",
    }
}

fn emit_opt_shadow(s: Option<ShadowPreset>) -> &'static str {
    match s {
        None => "None",
        Some(ShadowPreset::None) => "Some(::iss::__private_core::ShadowPreset::None)",
        Some(ShadowPreset::Xs) => "Some(::iss::__private_core::ShadowPreset::Xs)",
        Some(ShadowPreset::Sm) => "Some(::iss::__private_core::ShadowPreset::Sm)",
        Some(ShadowPreset::Md) => "Some(::iss::__private_core::ShadowPreset::Md)",
        Some(ShadowPreset::Lg) => "Some(::iss::__private_core::ShadowPreset::Lg)",
        Some(ShadowPreset::Xl) => "Some(::iss::__private_core::ShadowPreset::Xl)",
    }
}

fn emit_state(st: &StateStyle) -> String {
    if st.is_empty() {
        return String::from("::iss::__private_core::StateStyle::EMPTY");
    }
    format!(
        "::iss::__private_core::StateStyle {{ \
            bg: {}, \
            text_color: {}, \
            border_color: {}, \
            border_width: {}, \
            border_radius: {}, \
            ring_width: {}, \
            ring_color: {}, \
            shadow: {}, \
            opacity: {} \
        }}",
        emit_opt_color(st.bg),
        emit_opt_color(st.text_color),
        emit_opt_color(st.border_color),
        emit_opt_f32(st.border_width),
        emit_opt_f32_arr4(st.border_radius),
        emit_opt_f32(st.ring_width),
        emit_opt_color(st.ring_color),
        emit_opt_shadow(st.shadow),
        emit_opt_f32(st.opacity),
    )
}

fn emit_opt_patch(p: &Option<StylePatch>) -> String {
    let Some(s) = p else {
        return String::from("None");
    };
    if s.is_empty() {
        return String::from("None");
    }
    format!(
        "Some(::iss::__private_core::StylePatch {{ \
            pad_top: {}, \
            pad_right: {}, \
            pad_bottom: {}, \
            pad_left: {}, \
            margin_top: {}, \
            margin_right: {}, \
            margin_bottom: {}, \
            margin_left: {}, \
            margin_x_auto: {}, \
            gap_x: {}, \
            gap_y: {}, \
            width: {}, \
            height: {}, \
            min_width: {}, \
            max_width: {}, \
            min_height: {}, \
            max_height: {}, \
            aspect_ratio: {}, \
            columns: {}, \
            break_before: {}, \
            break_after: {}, \
            break_inside: {}, \
            box_decoration_break: {}, \
            box_sizing: {}, \
            display: {}, \
            visibility: {}, \
            float: {}, \
            clear: {}, \
            isolation: {}, \
            object_fit: {}, \
            object_position: {}, \
            display_flex: {}, \
            flex_direction: {}, \
            flex_wrap: {}, \
            flex_basis: {}, \
            flex_grow: {}, \
            flex_shrink: {}, \
            order: {}, \
            display_grid: {}, \
            grid_template_columns: {}, \
            grid_template_rows: {}, \
            grid_col_start: {}, \
            grid_col_end: {}, \
            grid_row_start: {}, \
            grid_row_end: {}, \
            grid_auto_flow: {}, \
            grid_auto_columns: {}, \
            grid_auto_rows: {}, \
            justify_content: {}, \
            justify_items: {}, \
            justify_self: {}, \
            align_content: {}, \
            align_items: {}, \
            align_self: {}, \
            overflow_x: {}, \
            overflow_y: {}, \
            overscroll_x: {}, \
            overscroll_y: {}, \
            position: {}, \
            pos_top: {}, \
            pos_right: {}, \
            pos_bottom: {}, \
            pos_left: {}, \
            z_index: {}, \
            bg: {}, \
            opacity: {}, \
            border_top: {}, \
            border_right: {}, \
            border_bottom: {}, \
            border_left: {}, \
            border_color: {}, \
            border_radius: {}, \
            ring_width: {}, \
            ring_color: {}, \
            divide_x: {}, \
            divide_y: {}, \
            divide_color: {}, \
            font_size: {}, \
            paired_line_height: {}, \
            line_height: {}, \
            font_weight: {}, \
            font_family: {}, \
            text_color: {}, \
            text_align: {}, \
            whitespace_nowrap: {}, \
            truncate: {}, \
            shadow: {} \
        }})",
        emit_opt_f32(s.pad_top),
        emit_opt_f32(s.pad_right),
        emit_opt_f32(s.pad_bottom),
        emit_opt_f32(s.pad_left),
        emit_opt_f32(s.margin_top),
        emit_opt_f32(s.margin_right),
        emit_opt_f32(s.margin_bottom),
        emit_opt_f32(s.margin_left),
        emit_opt_bool(s.margin_x_auto),
        emit_opt_f32(s.gap_x),
        emit_opt_f32(s.gap_y),
        emit_opt_length(s.width),
        emit_opt_length(s.height),
        emit_opt_length(s.min_width),
        emit_opt_length(s.max_width),
        emit_opt_length(s.min_height),
        emit_opt_length(s.max_height),
        emit_opt_aspect_ratio(s.aspect_ratio),
        emit_opt_columns(s.columns),
        emit_opt_break_edge(s.break_before),
        emit_opt_break_edge(s.break_after),
        emit_opt_break_inside(s.break_inside),
        emit_opt_box_decoration_break(s.box_decoration_break),
        emit_opt_box_sizing(s.box_sizing),
        emit_opt_display(s.display),
        emit_opt_visibility(s.visibility),
        emit_opt_float(s.float),
        emit_opt_clear(s.clear),
        emit_opt_isolation(s.isolation),
        emit_opt_object_fit(s.object_fit),
        emit_opt_object_position(s.object_position),
        emit_opt_bool(s.display_flex),
        emit_opt_flex_dir(s.flex_direction),
        emit_opt_flex_wrap(s.flex_wrap),
        emit_opt_length(s.flex_basis),
        emit_opt_f32(s.flex_grow),
        emit_opt_f32(s.flex_shrink),
        emit_opt_i32(s.order),
        emit_opt_bool(s.display_grid),
        emit_opt_grid_template(s.grid_template_columns),
        emit_opt_grid_template(s.grid_template_rows),
        emit_opt_grid_line(s.grid_col_start),
        emit_opt_grid_line(s.grid_col_end),
        emit_opt_grid_line(s.grid_row_start),
        emit_opt_grid_line(s.grid_row_end),
        emit_opt_grid_auto_flow(s.grid_auto_flow),
        emit_opt_grid_track(s.grid_auto_columns),
        emit_opt_grid_track(s.grid_auto_rows),
        emit_opt_justify(s.justify_content),
        emit_opt_justify_items(s.justify_items),
        emit_opt_justify_self(s.justify_self),
        emit_opt_align_content(s.align_content),
        emit_opt_align(s.align_items),
        emit_opt_align_self(s.align_self),
        emit_opt_overflow(s.overflow_x),
        emit_opt_overflow(s.overflow_y),
        emit_opt_overscroll(s.overscroll_x),
        emit_opt_overscroll(s.overscroll_y),
        emit_opt_position(s.position),
        emit_opt_offset(s.pos_top),
        emit_opt_offset(s.pos_right),
        emit_opt_offset(s.pos_bottom),
        emit_opt_offset(s.pos_left),
        emit_opt_z_index(s.z_index),
        emit_opt_color(s.bg),
        emit_opt_f32(s.opacity),
        emit_opt_f32(s.border_top),
        emit_opt_f32(s.border_right),
        emit_opt_f32(s.border_bottom),
        emit_opt_f32(s.border_left),
        emit_opt_color(s.border_color),
        emit_opt_f32_arr4_opts(s.border_radius),
        emit_opt_f32(s.ring_width),
        emit_opt_color(s.ring_color),
        emit_opt_f32(s.divide_x),
        emit_opt_f32(s.divide_y),
        emit_opt_color(s.divide_color),
        emit_opt_f32(s.font_size),
        emit_opt_f32(s.paired_line_height),
        emit_opt_line_height(s.line_height),
        emit_opt_font_weight(s.font_weight),
        emit_opt_font_family(s.font_family),
        emit_opt_color(s.text_color),
        emit_opt_text_align(s.text_align),
        emit_opt_bool(s.whitespace_nowrap),
        emit_opt_bool(s.truncate),
        emit_opt_shadow(s.shadow),
    )
}

fn emit_style(s: &IssStyle) -> String {
    format!(
        "::iss::__private_core::IssStyle {{ \
            pad_top: {}, \
            pad_right: {}, \
            pad_bottom: {}, \
            pad_left: {}, \
            margin_top: {}, \
            margin_right: {}, \
            margin_bottom: {}, \
            margin_left: {}, \
            margin_x_auto: {}, \
            gap_x: {}, \
            gap_y: {}, \
            width: {}, \
            height: {}, \
            min_width: {}, \
            max_width: {}, \
            min_height: {}, \
            max_height: {}, \
            aspect_ratio: {}, \
            columns: {}, \
            break_before: {}, \
            break_after: {}, \
            break_inside: {}, \
            box_decoration_break: {}, \
            box_sizing: {}, \
            display: {}, \
            visibility: {}, \
            float: {}, \
            clear: {}, \
            isolation: {}, \
            object_fit: {}, \
            object_position: {}, \
            display_flex: {}, \
            flex_direction: {}, \
            flex_wrap: {}, \
            flex_basis: {}, \
            flex_grow: {}, \
            flex_shrink: {}, \
            order: {}, \
            display_grid: {}, \
            grid_template_columns: {}, \
            grid_template_rows: {}, \
            grid_col_start: {}, \
            grid_col_end: {}, \
            grid_row_start: {}, \
            grid_row_end: {}, \
            grid_auto_flow: {}, \
            grid_auto_columns: {}, \
            grid_auto_rows: {}, \
            justify_content: {}, \
            justify_items: {}, \
            justify_self: {}, \
            align_content: {}, \
            align_items: {}, \
            align_self: {}, \
            overflow_x: {}, \
            overflow_y: {}, \
            overscroll_x: {}, \
            overscroll_y: {}, \
            position: {}, \
            pos_top: {}, \
            pos_right: {}, \
            pos_bottom: {}, \
            pos_left: {}, \
            z_index: {}, \
            bg: {}, \
            opacity: {}, \
            border_top: {}, \
            border_right: {}, \
            border_bottom: {}, \
            border_left: {}, \
            border_color: {}, \
            border_radius: {}, \
            ring_width: {}, \
            ring_color: {}, \
            divide_x: {}, \
            divide_y: {}, \
            divide_color: {}, \
            font_size: {}, \
            paired_line_height: {}, \
            line_height: {}, \
            font_weight: {}, \
            font_family: {}, \
            text_color: {}, \
            text_align: {}, \
            whitespace_nowrap: {}, \
            truncate: {}, \
            shadow: {}, \
            hover: {}, \
            active: {}, \
            focus: {}, \
            disabled: {}, \
            sm: {}, \
            md: {}, \
            lg: {}, \
            xl: {}, \
            dark: {}, \
            dark_hover: {}, \
            dark_active: {}, \
            dark_focus: {}, \
            dark_disabled: {} \
        }}",
        emit_opt_f32(s.pad_top),
        emit_opt_f32(s.pad_right),
        emit_opt_f32(s.pad_bottom),
        emit_opt_f32(s.pad_left),
        emit_opt_f32(s.margin_top),
        emit_opt_f32(s.margin_right),
        emit_opt_f32(s.margin_bottom),
        emit_opt_f32(s.margin_left),
        s.margin_x_auto,
        emit_opt_f32(s.gap_x),
        emit_opt_f32(s.gap_y),
        emit_opt_length(s.width),
        emit_opt_length(s.height),
        emit_opt_length(s.min_width),
        emit_opt_length(s.max_width),
        emit_opt_length(s.min_height),
        emit_opt_length(s.max_height),
        emit_opt_aspect_ratio(s.aspect_ratio),
        emit_opt_columns(s.columns),
        emit_opt_break_edge(s.break_before),
        emit_opt_break_edge(s.break_after),
        emit_opt_break_inside(s.break_inside),
        emit_opt_box_decoration_break(s.box_decoration_break),
        emit_opt_box_sizing(s.box_sizing),
        emit_opt_display(s.display),
        emit_opt_visibility(s.visibility),
        emit_opt_float(s.float),
        emit_opt_clear(s.clear),
        emit_opt_isolation(s.isolation),
        emit_opt_object_fit(s.object_fit),
        emit_opt_object_position(s.object_position),
        s.display_flex,
        emit_opt_flex_dir(s.flex_direction),
        emit_opt_flex_wrap(s.flex_wrap),
        emit_opt_length(s.flex_basis),
        emit_opt_f32(s.flex_grow),
        emit_opt_f32(s.flex_shrink),
        emit_opt_i32(s.order),
        s.display_grid,
        emit_opt_grid_template(s.grid_template_columns),
        emit_opt_grid_template(s.grid_template_rows),
        emit_opt_grid_line(s.grid_col_start),
        emit_opt_grid_line(s.grid_col_end),
        emit_opt_grid_line(s.grid_row_start),
        emit_opt_grid_line(s.grid_row_end),
        emit_opt_grid_auto_flow(s.grid_auto_flow),
        emit_opt_grid_track(s.grid_auto_columns),
        emit_opt_grid_track(s.grid_auto_rows),
        emit_opt_justify(s.justify_content),
        emit_opt_justify_items(s.justify_items),
        emit_opt_justify_self(s.justify_self),
        emit_opt_align_content(s.align_content),
        emit_opt_align(s.align_items),
        emit_opt_align_self(s.align_self),
        emit_opt_overflow(s.overflow_x),
        emit_opt_overflow(s.overflow_y),
        emit_opt_overscroll(s.overscroll_x),
        emit_opt_overscroll(s.overscroll_y),
        emit_opt_position(s.position),
        emit_opt_offset(s.pos_top),
        emit_opt_offset(s.pos_right),
        emit_opt_offset(s.pos_bottom),
        emit_opt_offset(s.pos_left),
        emit_opt_z_index(s.z_index),
        emit_opt_color(s.bg),
        emit_opt_f32(s.opacity),
        emit_opt_f32(s.border_top),
        emit_opt_f32(s.border_right),
        emit_opt_f32(s.border_bottom),
        emit_opt_f32(s.border_left),
        emit_opt_color(s.border_color),
        emit_opt_f32_arr4(s.border_radius),
        emit_opt_f32(s.ring_width),
        emit_opt_color(s.ring_color),
        emit_opt_f32(s.divide_x),
        emit_opt_f32(s.divide_y),
        emit_opt_color(s.divide_color),
        emit_opt_f32(s.font_size),
        emit_opt_f32(s.paired_line_height),
        emit_opt_line_height(s.line_height),
        emit_opt_font_weight(s.font_weight),
        emit_opt_font_family(s.font_family),
        emit_opt_color(s.text_color),
        emit_opt_text_align(s.text_align),
        s.whitespace_nowrap,
        s.truncate,
        emit_opt_shadow(s.shadow),
        emit_state(&s.hover),
        emit_state(&s.active),
        emit_state(&s.focus),
        emit_state(&s.disabled),
        emit_opt_patch(&s.sm),
        emit_opt_patch(&s.md),
        emit_opt_patch(&s.lg),
        emit_opt_patch(&s.xl),
        emit_opt_patch(&s.dark),
        emit_state(&s.dark_hover),
        emit_state(&s.dark_active),
        emit_state(&s.dark_focus),
        emit_state(&s.dark_disabled),
    )
}
