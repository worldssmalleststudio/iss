//! Strict Tailwind CSS v4 utility class parser over the single [`StyleOp`] schema.
//!
//! Also supports strictly opt-in **ISS Desktop Extensions** (`glass-sheet-dark/light`,
//! `glass-sidebar`, `glass-pane-dark/light`, `glass-card-dark/light`, `glass-input-dark/light`)
//! calibrated for `wgpu` linear-sRGB compositing.

use std::fmt;

use crate::color::{parse_alpha_modifier_value, parse_arbitrary_color, parse_color_token, IssColor};
use crate::style::{
    encode_paired_line_height, AccentColor, AlignContent, AlignItems, AlignSelf, AnimationPreset,
    Appearance, AspectRatio, BackfaceVisibility, BgAttachment, BgBlendMode, BgClip,
    BgColorKeyword, BgCoord, BgOrigin, BgPositionPreset, BgRepeat, BgSizeDim, BgSizePreset,
    BorderCollapse, BorderColorKeyword, BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge,
    BreakInside, CaptionSide, CaretColor, Clear, ColorScheme, Columns, CompactGridTrack,
    CompactShadow, ContentValue, Cursor, DecorationColor, Display, DropShadowPreset, FieldSizing,
    FlexDirection, FlexWrap, Float, FontFamily, FontSmoothing, FontStretch, FontStyle,
    FontVariantNumeric, FontWeight, ForcedColorAdjust, GradientDirection, GradientInterp,
    GridAutoFlow, GridLine, GridTemplate, GridTrack, GridTrackBound, Hyphens, InsetShadowPreset,
    Isolation, IssLength, IssOffset, IssStyle, JustifyContent, JustifyItems, JustifySelf,
    LetterSpacing, LineClamp, LineHeight, ListStyleImage, ListStylePosition, ListStyleType,
    MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat, MaskType, MixBlendMode, ObjectFit,
    ObjectPosition, OutlineColor, OutlineStyle, Overflow, OverflowWrap, OverscrollBehavior,
    PointerEvents, Position, RadialExtent, RadialShape, Resize, ScrollBehavior, ScrollSnapAlign,
    ScrollSnapStop, ScrollSnapStrictness, ScrollSnapType, ScrollbarColorPart, ScrollbarGutter,
    ScrollbarWidth, ShadowColor, ShadowPreset, StepPosition, StyleOp, SvgPaint, TableLayout,
    TextAlign, TextColorKeyword, TextDecorationLine, TextDecorationStyle, TextDecorationThickness,
    TextOverflow, TextShadowPreset, TextStrSlot, TextTransform, TextUnderlineOffset, TextWrap,
    TouchAction, TransformStyle, TransitionBehavior, TransitionProperty, TransitionTiming,
    UserSelect, VariantEntry, VariantKey, VerticalAlign, Visibility, WhiteSpace, WillChange,
    WordBreak, ZIndex, MAX_GRID_TRACKS,
};

/// Error returned when parsing a Tailwind utility class list fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub token: String,
    pub message: String,
}

impl ParseError {
    pub fn unknown(token: &str) -> Self {
        let message = match suggest_class_fix(token) {
            Some(hint) => format!("unknown Tailwind class '{token}' ({hint})"),
            None => format!("unknown Tailwind class '{token}'"),
        };
        Self {
            token: token.to_owned(),
            message,
        }
    }

    pub fn invalid(token: &str, reason: &str) -> Self {
        Self {
            token: token.to_owned(),
            message: format!("invalid Tailwind class '{token}': {reason}"),
        }
    }

    /// Formats a rich compile-time diagnostic message for `tw!(...)`, always naming the
    /// offending token and providing either a typo suggestion or a concise fix hint.
    pub fn diagnostic(&self) -> String {
        if self.message.contains("(did you mean ") || self.message.contains("(hint:") {
            format!("tw! error: {}", self.message)
        } else {
            format!(
                "tw! error: {} (hint: check Tailwind CSS v4 utility spelling or use arbitrary syntax like 'prop-[value]')",
                self.message
            )
        }
    }
}

fn levenshtein_bounded(a: &str, b: &str, max_dist: usize) -> Option<usize> {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len().abs_diff(bb.len()) > max_dist {
        return None;
    }
    let m = bb.len();
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut curr = vec![0usize; m + 1];
    for (i, &ac) in ab.iter().enumerate() {
        curr[0] = i + 1;
        let mut row_min = curr[0];
        for (j, &bc) in bb.iter().enumerate() {
            let cost = usize::from(ac != bc);
            let val = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + cost);
            curr[j + 1] = val;
            if val < row_min {
                row_min = val;
            }
        }
        if row_min > max_dist {
            return None;
        }
        core::mem::swap(&mut prev, &mut curr);
    }
    let d = prev[m];
    (d <= max_dist).then_some(d)
}

fn suggest_class_fix(raw_token: &str) -> Option<String> {
    const VARIANTS: &[&str] = &[
        "sm", "md", "lg", "xl", "2xl", "dark", "hover", "active", "focus", "focus-visible",
        "disabled",
    ];
    const COLOR_FAMILIES: &[&str] = &[
        "slate", "gray", "zinc", "neutral", "stone", "red", "orange", "amber", "yellow", "lime",
        "green", "emerald", "teal", "cyan", "sky", "blue", "indigo", "violet", "purple",
        "fuchsia", "pink", "rose",
    ];
    const COLOR_PREFIXES: &[&str] = &[
        "bg-", "text-", "border-t-", "border-r-", "border-b-", "border-l-", "border-x-",
        "border-y-", "border-s-", "border-e-", "border-", "divide-", "inset-ring-", "ring-",
        "outline-", "decoration-", "from-", "via-", "to-", "inset-shadow-", "text-shadow-",
        "drop-shadow-", "shadow-", "fill-", "stroke-", "accent-", "caret-",
        "scrollbar-thumb-", "scrollbar-track-",
    ];
    const COMMON_CLASSES: &[&str] = &[
        "block", "inline", "inline-block", "flex", "inline-flex", "grid", "inline-grid", "hidden",
        "contents", "table", "relative", "absolute", "fixed", "sticky", "static",
        "flex-row", "flex-col", "flex-row-reverse", "flex-col-reverse", "flex-wrap", "flex-nowrap",
        "flex-1", "flex-auto", "flex-initial", "flex-none", "grow", "grow-0", "shrink", "shrink-0",
        "items-start", "items-center", "items-end", "items-stretch", "items-baseline",
        "justify-start", "justify-center", "justify-end", "justify-between", "justify-around",
        "justify-evenly", "justify-stretch", "place-items-center", "place-content-center",
        "self-auto", "self-start", "self-center", "self-end", "self-stretch",
        "overflow-hidden", "overflow-clip", "overflow-auto", "overflow-scroll", "overflow-visible",
        "w-full", "w-auto", "w-fit", "w-min", "w-max", "w-screen",
        "h-full", "h-auto", "h-fit", "h-min", "h-max", "h-screen",
        "rounded", "rounded-none", "rounded-xs", "rounded-sm", "rounded-md", "rounded-lg",
        "rounded-xl", "rounded-2xl", "rounded-3xl", "rounded-full",
        "border", "border-solid", "border-dashed", "border-dotted", "border-double", "border-none",
        "outline", "outline-none", "outline-hidden", "outline-solid", "outline-dashed",
        "shadow-2xs", "shadow-xs", "shadow-sm", "shadow-md", "shadow-lg", "shadow-xl",
        "shadow-2xl", "shadow-none",
        "opacity-0", "opacity-25", "opacity-50", "opacity-75", "opacity-100",
        "font-thin", "font-light", "font-normal", "font-medium", "font-semibold", "font-bold",
        "font-extrabold", "font-black", "font-sans", "font-serif", "font-mono",
        "italic", "not-italic", "underline", "overline", "line-through", "no-underline",
        "uppercase", "lowercase", "capitalize", "normal-case", "truncate", "whitespace-nowrap",
        "text-left", "text-center", "text-right", "text-justify", "text-xs", "text-sm",
        "text-base", "text-lg", "text-xl", "text-2xl", "text-3xl",
        "leading-none", "leading-tight", "leading-snug", "leading-normal", "leading-relaxed",
        "leading-loose", "tracking-tighter", "tracking-tight", "tracking-normal", "tracking-wide",
        "tracking-wider", "tracking-widest",
        "cursor-pointer", "cursor-default", "cursor-not-allowed", "cursor-text", "cursor-grab",
        "pointer-events-none", "pointer-events-auto", "select-none", "select-text", "select-all",
        "sr-only", "not-sr-only", "visible", "invisible", "collapse", "isolate",
        "transition", "transition-all", "transition-colors", "transition-opacity",
        "transition-transform", "transition-none", "animate-spin", "animate-ping",
        "animate-pulse", "animate-bounce", "animate-none",
        "backdrop-blur-sm", "backdrop-blur-md", "backdrop-blur-lg", "backdrop-blur-xl",
    ];

    // 1. Check variant prefix typo (e.g. `hovr:p-4`, `drak:bg-zinc-900`, `focus-visble:outline-2`).
    let mut prefix_acc = String::new();
    let mut rest = raw_token;
    while let Some((p, next)) = split_variant_colon(rest) {
        if parse_variant_prefix(p).is_none() {
            let mut best: Option<(&str, usize)> = None;
            for &v in VARIANTS {
                if let Some(d) = levenshtein_bounded(p, v, 2) {
                    if best.is_none_or(|(_, bd)| d < bd) {
                        best = Some((v, d));
                    }
                }
            }
            if let Some((v, _)) = best {
                return Some(format!("did you mean '{prefix_acc}{v}:{next}'?"));
            }
            return None;
        }
        prefix_acc.push_str(p);
        prefix_acc.push(':');
        rest = next;
    }

    let (imp_prefix, core, imp_suffix) = if let Some(s) = rest.strip_suffix('!') {
        ("", s, "!")
    } else if let Some(s) = rest.strip_prefix('!') {
        ("!", s, "")
    } else {
        ("", rest, "")
    };

    // 2. Common Tailwind v3 -> v4 migration hints.
    if core.starts_with("bg-opacity-") {
        return Some(String::from(
            "hint: Tailwind v4 uses color opacity modifiers like 'bg-<color>/50'",
        ));
    }
    if core.starts_with("text-opacity-") {
        return Some(String::from(
            "hint: Tailwind v4 uses color opacity modifiers like 'text-<color>/50'",
        ));
    }
    if core.starts_with("border-opacity-") {
        return Some(String::from(
            "hint: Tailwind v4 uses color opacity modifiers like 'border-<color>/50'",
        ));
    }
    if core.starts_with("ring-opacity-") {
        return Some(String::from(
            "hint: Tailwind v4 uses color opacity modifiers like 'ring-<color>/50'",
        ));
    }
    if core == "flex-grow" || core == "flex-grow-1" {
        return Some(format!("did you mean '{prefix_acc}{imp_prefix}grow{imp_suffix}'?"));
    }
    if core == "flex-grow-0" {
        return Some(format!("did you mean '{prefix_acc}{imp_prefix}grow-0{imp_suffix}'?"));
    }
    if core == "flex-shrink" || core == "flex-shrink-1" {
        return Some(format!("did you mean '{prefix_acc}{imp_prefix}shrink{imp_suffix}'?"));
    }
    if core == "flex-shrink-0" {
        return Some(format!("did you mean '{prefix_acc}{imp_prefix}shrink-0{imp_suffix}'?"));
    }
    if core == "overflow-ellipsis" {
        return Some(format!("did you mean '{prefix_acc}{imp_prefix}text-ellipsis{imp_suffix}'?"));
    }

    // 3. Color family / shade typo on color utilities (e.g. `bg-blu-500` -> `bg-blue-500`).
    for &cp in COLOR_PREFIXES {
        if let Some(col_rest) = core.strip_prefix(cp) {
            let (base_col, alpha_part) = match split_top_level_slash(col_rest) {
                Some((l, r)) => (l, Some(r)),
                None => (col_rest, None),
            };
            if let Some((fam, shade)) = base_col.rsplit_once('-') {
                let valid_shades = [
                    "50", "100", "200", "300", "400", "500", "600", "700", "800", "900", "950",
                ];
                if COLOR_FAMILIES.contains(&fam) && !valid_shades.contains(&shade) {
                    return Some(String::from(
                        "hint: valid Tailwind color shades are 50, 100..900, 950",
                    ));
                }
                if valid_shades.contains(&shade) {
                    let max_d = if fam.len() <= 3 { 1 } else { 2 };
                    let mut best: Option<(&str, usize)> = None;
                    for &cf in COLOR_FAMILIES {
                        if let Some(d) = levenshtein_bounded(fam, cf, max_d) {
                            if best.is_none_or(|(_, bd)| d < bd) {
                                best = Some((cf, d));
                            }
                        }
                    }
                    if let Some((cf, _)) = best {
                        let alpha_s = alpha_part.map_or(String::new(), |a| format!("/{a}"));
                        return Some(format!(
                            "did you mean '{prefix_acc}{imp_prefix}{cp}{cf}-{shade}{alpha_s}{imp_suffix}'?"
                        ));
                    }
                }
            }
            break;
        }
    }

    // 4. Common utility class typos (Levenshtein distance <= 2).
    let max_d = if core.len() <= 4 { 1 } else { 2 };
    let mut best: Option<(&str, usize)> = None;
    for &cand in COMMON_CLASSES {
        if let Some(d) = levenshtein_bounded(core, cand, max_d) {
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((cand, d));
            }
        }
    }
    best.map(|(cand, _)| format!("did you mean '{prefix_acc}{imp_prefix}{cand}{imp_suffix}'?"))
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParseError {}

/// Single-schema sink receiving [`StyleOp`]s for base styles or sparse conditional variants.
pub(crate) trait StyleSink {
    fn push_op(&mut self, op: StyleOp);
    fn push_variant_op(&mut self, key: VariantKey, op: StyleOp);

    #[inline]
    fn set_pad(&mut self, t: Option<f32>, r: Option<f32>, b: Option<f32>, l: Option<f32>) {
        if let (Some(tv), Some(rv), Some(bv), Some(lv)) = (t, r, b, l) {
            if tv == rv && rv == bv && bv == lv {
                self.push_op(StyleOp::Pad { mask: 0b1111, px: tv });
                return;
            }
        }
        if let (Some(tv), None, Some(bv), None) = (t, r, b, l) {
            if tv == bv {
                self.push_op(StyleOp::Pad { mask: 0b0101, px: tv });
                return;
            }
        }
        if let (None, Some(rv), None, Some(lv)) = (t, r, b, l) {
            if rv == lv {
                self.push_op(StyleOp::Pad { mask: 0b1010, px: rv });
                return;
            }
        }
        if let Some(v) = t { self.push_op(StyleOp::Pad { mask: 0b0001, px: v }); }
        if let Some(v) = r { self.push_op(StyleOp::Pad { mask: 0b0010, px: v }); }
        if let Some(v) = b { self.push_op(StyleOp::Pad { mask: 0b0100, px: v }); }
        if let Some(v) = l { self.push_op(StyleOp::Pad { mask: 0b1000, px: v }); }
    }

    #[inline]
    fn set_margin(
        &mut self,
        t: Option<f32>,
        r: Option<f32>,
        b: Option<f32>,
        l: Option<f32>,
        clear_x_auto: bool,
    ) {
        let clr = if clear_x_auto { 0b10000 } else { 0 };
        if let (Some(tv), Some(rv), Some(bv), Some(lv)) = (t, r, b, l) {
            if tv == rv && rv == bv && bv == lv {
                self.push_op(StyleOp::Margin { mask: 0b01111 | clr, px: tv });
                return;
            }
        }
        if let (Some(tv), None, Some(bv), None) = (t, r, b, l) {
            if tv == bv {
                self.push_op(StyleOp::Margin { mask: 0b00101 | clr, px: tv });
                return;
            }
        }
        if let (None, Some(rv), None, Some(lv)) = (t, r, b, l) {
            if rv == lv {
                self.push_op(StyleOp::Margin { mask: 0b01010 | clr, px: rv });
                return;
            }
        }
        if let Some(v) = t { self.push_op(StyleOp::Margin { mask: 0b00001, px: v }); }
        if let Some(v) = r { self.push_op(StyleOp::Margin { mask: 0b00010 | clr, px: v }); }
        if let Some(v) = b { self.push_op(StyleOp::Margin { mask: 0b00100, px: v }); }
        if let Some(v) = l { self.push_op(StyleOp::Margin { mask: 0b01000 | clr, px: v }); }
    }

    #[inline] fn set_margin_x_auto(&mut self) { self.push_op(StyleOp::MarginXAuto); }
    #[inline] fn set_margin_auto(&mut self, mask: u8) { self.push_op(StyleOp::MarginAuto(mask)); }
    #[inline] fn set_space_x(&mut self, px: f32) { self.push_op(StyleOp::SpaceX(px)); }
    #[inline] fn set_space_y(&mut self, px: f32) { self.push_op(StyleOp::SpaceY(px)); }
    #[inline] fn set_space_x_reverse(&mut self) { self.push_op(StyleOp::SpaceXReverse); }
    #[inline] fn set_space_y_reverse(&mut self) { self.push_op(StyleOp::SpaceYReverse); }
    #[inline]
    fn set_gap(&mut self, x: Option<f32>, y: Option<f32>) {
        match (x, y) {
            (Some(xv), Some(yv)) if xv == yv => self.push_op(StyleOp::Gap { mask: 0b11, px: xv }),
            (gx, gy) => {
                if let Some(v) = gx { self.push_op(StyleOp::Gap { mask: 0b01, px: v }); }
                if let Some(v) = gy { self.push_op(StyleOp::Gap { mask: 0b10, px: v }); }
            }
        }
    }
    #[inline] fn set_width(&mut self, len: IssLength) { self.push_op(StyleOp::Width(len)); }
    #[inline] fn set_height(&mut self, len: IssLength) { self.push_op(StyleOp::Height(len)); }
    #[inline] fn set_min_width(&mut self, len: IssLength) { self.push_op(StyleOp::MinWidth(len)); }
    #[inline] fn set_max_width(&mut self, len: IssLength) { self.push_op(StyleOp::MaxWidth(len)); }
    #[inline] fn set_min_height(&mut self, len: IssLength) { self.push_op(StyleOp::MinHeight(len)); }
    #[inline] fn set_max_height(&mut self, len: IssLength) { self.push_op(StyleOp::MaxHeight(len)); }
    #[inline] fn set_inline_size(&mut self, len: IssLength) { self.push_op(StyleOp::InlineSize(len)); }
    #[inline] fn set_min_inline_size(&mut self, len: IssLength) { self.push_op(StyleOp::MinInlineSize(len)); }
    #[inline] fn set_max_inline_size(&mut self, len: IssLength) { self.push_op(StyleOp::MaxInlineSize(len)); }
    #[inline] fn set_block_size(&mut self, len: IssLength) { self.push_op(StyleOp::BlockSize(len)); }
    #[inline] fn set_min_block_size(&mut self, len: IssLength) { self.push_op(StyleOp::MinBlockSize(len)); }
    #[inline] fn set_max_block_size(&mut self, len: IssLength) { self.push_op(StyleOp::MaxBlockSize(len)); }
    #[inline] fn set_aspect_ratio(&mut self, ar: AspectRatio) { self.push_op(StyleOp::AspectRatio(ar)); }
    #[inline] fn set_columns(&mut self, cols: Columns) { self.push_op(StyleOp::Columns(cols)); }
    #[inline] fn set_break_before(&mut self, b: BreakEdge) { self.push_op(StyleOp::BreakBefore(b)); }
    #[inline] fn set_break_after(&mut self, b: BreakEdge) { self.push_op(StyleOp::BreakAfter(b)); }
    #[inline] fn set_break_inside(&mut self, b: BreakInside) { self.push_op(StyleOp::BreakInside(b)); }
    #[inline] fn set_box_decoration_break(&mut self, b: BoxDecorationBreak) { self.push_op(StyleOp::BoxDecorationBreak(b)); }
    #[inline] fn set_box_sizing(&mut self, b: BoxSizing) { self.push_op(StyleOp::BoxSizing(b)); }
    #[inline] fn set_display(&mut self, d: Display) { self.push_op(StyleOp::Display(d)); }
    #[inline] fn set_visibility(&mut self, v: Visibility) { self.push_op(StyleOp::Visibility(v)); }
    #[inline] fn set_float(&mut self, f: Float) { self.push_op(StyleOp::Float(f)); }
    #[inline] fn set_clear(&mut self, c: Clear) { self.push_op(StyleOp::Clear(c)); }
    #[inline] fn set_isolation(&mut self, i: Isolation) { self.push_op(StyleOp::Isolation(i)); }
    #[inline] fn set_object_fit(&mut self, f: ObjectFit) { self.push_op(StyleOp::ObjectFit(f)); }
    #[inline] fn set_object_position(&mut self, p: ObjectPosition) { self.push_op(StyleOp::ObjectPosition(p)); }
    #[inline] fn set_flex_direction(&mut self, dir: FlexDirection) { self.push_op(StyleOp::FlexDirection(dir)); }
    #[inline] fn set_flex_wrap(&mut self, wrap: FlexWrap) { self.push_op(StyleOp::FlexWrap(wrap)); }
    #[inline] fn set_flex_basis(&mut self, basis: IssLength) { self.push_op(StyleOp::FlexBasis(basis)); }
    #[inline] fn set_flex_grow(&mut self, grow: f32) { self.push_op(StyleOp::FlexGrow(grow)); }
    #[inline] fn set_flex_shrink(&mut self, shrink: f32) { self.push_op(StyleOp::FlexShrink(shrink)); }
    #[inline]
    fn set_flex_shorthand(&mut self, grow: f32, shrink: f32, basis: IssLength) {
        self.push_op(StyleOp::FlexGrow(grow));
        self.push_op(StyleOp::FlexShrink(shrink));
        self.push_op(StyleOp::FlexBasis(basis));
    }
    #[inline] fn set_order(&mut self, order: i32) { self.push_op(StyleOp::Order(order)); }
    #[inline]
    fn set_grid_template_columns(&mut self, tpl: GridTemplate) {
        match tpl {
            GridTemplate::None => self.push_op(StyleOp::GridColsNone),
            GridTemplate::Subgrid => self.push_op(StyleOp::GridColsSubgrid),
            GridTemplate::RepeatEqual(n) => self.push_op(StyleOp::GridColsRepeat(n)),
            GridTemplate::Tracks { tracks, len } => {
                self.push_op(StyleOp::GridColsResetTracks);
                for &tr in tracks.iter().take(len as usize) {
                    self.push_op(StyleOp::GridColsPushTrack(tr));
                }
            }
        }
    }
    #[inline]
    fn set_grid_template_rows(&mut self, tpl: GridTemplate) {
        match tpl {
            GridTemplate::None => self.push_op(StyleOp::GridRowsNone),
            GridTemplate::Subgrid => self.push_op(StyleOp::GridRowsSubgrid),
            GridTemplate::RepeatEqual(n) => self.push_op(StyleOp::GridRowsRepeat(n)),
            GridTemplate::Tracks { tracks, len } => {
                self.push_op(StyleOp::GridRowsResetTracks);
                for &tr in tracks.iter().take(len as usize) {
                    self.push_op(StyleOp::GridRowsPushTrack(tr));
                }
            }
        }
    }
    #[inline]
    fn set_grid_col(&mut self, start: Option<GridLine>, end: Option<GridLine>) {
        if let Some(s) = start { self.push_op(StyleOp::GridColStart(s)); }
        if let Some(e) = end { self.push_op(StyleOp::GridColEnd(e)); }
    }
    #[inline]
    fn set_grid_row(&mut self, start: Option<GridLine>, end: Option<GridLine>) {
        if let Some(s) = start { self.push_op(StyleOp::GridRowStart(s)); }
        if let Some(e) = end { self.push_op(StyleOp::GridRowEnd(e)); }
    }
    #[inline] fn set_grid_auto_flow(&mut self, flow: GridAutoFlow) { self.push_op(StyleOp::GridAutoFlow(flow)); }
    #[inline] fn set_grid_auto_columns(&mut self, track: GridTrack) { self.push_op(StyleOp::GridAutoColumns(CompactGridTrack::from_track(track))); }
    #[inline] fn set_grid_auto_rows(&mut self, track: GridTrack) { self.push_op(StyleOp::GridAutoRows(CompactGridTrack::from_track(track))); }
    #[inline] fn set_justify_content(&mut self, j: JustifyContent) { self.push_op(StyleOp::JustifyContent(j)); }
    #[inline] fn set_justify_items(&mut self, ji: JustifyItems) { self.push_op(StyleOp::JustifyItems(ji)); }
    #[inline] fn set_justify_self(&mut self, js: JustifySelf) { self.push_op(StyleOp::JustifySelf(js)); }
    #[inline] fn set_align_content(&mut self, ac: AlignContent) { self.push_op(StyleOp::AlignContent(ac)); }
    #[inline] fn set_align_items(&mut self, a: AlignItems) { self.push_op(StyleOp::AlignItems(a)); }
    #[inline] fn set_align_self(&mut self, aself: AlignSelf) { self.push_op(StyleOp::AlignSelf(aself)); }
    #[inline]
    fn set_overflow(&mut self, x: Option<Overflow>, y: Option<Overflow>) {
        if let Some(v) = x { self.push_op(StyleOp::OverflowX(v)); }
        if let Some(v) = y { self.push_op(StyleOp::OverflowY(v)); }
    }
    #[inline]
    fn set_overscroll(&mut self, x: Option<OverscrollBehavior>, y: Option<OverscrollBehavior>) {
        if let Some(v) = x { self.push_op(StyleOp::OverscrollX(v)); }
        if let Some(v) = y { self.push_op(StyleOp::OverscrollY(v)); }
    }
    #[inline] fn set_position(&mut self, p: Position) { self.push_op(StyleOp::Position(p)); }
    #[inline]
    fn set_pos(
        &mut self,
        t: Option<IssOffset>,
        r: Option<IssOffset>,
        b: Option<IssOffset>,
        l: Option<IssOffset>,
    ) {
        if let Some(v) = t { self.push_op(StyleOp::PosTop(v)); }
        if let Some(v) = r { self.push_op(StyleOp::PosRight(v)); }
        if let Some(v) = b { self.push_op(StyleOp::PosBottom(v)); }
        if let Some(v) = l { self.push_op(StyleOp::PosLeft(v)); }
    }
    #[inline] fn set_z_index(&mut self, z: ZIndex) { self.push_op(StyleOp::ZIndex(z)); }
    #[inline] fn set_bg(&mut self, c: IssColor) { self.push_op(StyleOp::Bg(c)); }
    #[inline] fn set_bg_color_keyword(&mut self, kw: BgColorKeyword) { self.push_op(StyleOp::BgColorKeyword(kw)); }
    #[inline] fn set_bg_attachment(&mut self, a: BgAttachment) { self.push_op(StyleOp::BgAttachment(a)); }
    #[inline] fn set_bg_clip(&mut self, c: BgClip) { self.push_op(StyleOp::BgClip(c)); }
    #[inline] fn set_bg_origin(&mut self, o: BgOrigin) { self.push_op(StyleOp::BgOrigin(o)); }
    #[inline] fn set_bg_position_preset(&mut self, p: BgPositionPreset) { self.push_op(StyleOp::BgPositionPreset(p)); }
    #[inline] fn set_bg_position_coords(&mut self, x: BgCoord, y: BgCoord) {
        self.push_op(StyleOp::BgPosX(x));
        self.push_op(StyleOp::BgPosY(y));
    }
    #[inline] fn set_bg_repeat(&mut self, r: BgRepeat) { self.push_op(StyleOp::BgRepeat(r)); }
    #[inline] fn set_bg_size_preset(&mut self, p: BgSizePreset) { self.push_op(StyleOp::BgSizePreset(p)); }
    #[inline] fn set_bg_size_custom(&mut self, w: BgSizeDim, h: BgSizeDim) {
        self.push_op(StyleOp::BgSizeX(w));
        self.push_op(StyleOp::BgSizeY(h));
    }
    #[inline] fn set_bg_image_none(&mut self) { self.push_op(StyleOp::BgImageNone); }
    #[inline] fn set_bg_linear_dir(&mut self, d: GradientDirection) { self.push_op(StyleOp::BgLinearDir(d)); }
    #[inline] fn set_bg_linear_angle(&mut self, deg: f32) { self.push_op(StyleOp::BgLinearAngle(deg)); }
    #[inline] fn set_bg_radial(&mut self) { self.push_op(StyleOp::BgRadial); }
    #[inline] fn set_bg_radial_shape(&mut self, s: RadialShape) { self.push_op(StyleOp::BgRadialShape(s)); }
    #[inline] fn set_bg_radial_extent(&mut self, e: RadialExtent) { self.push_op(StyleOp::BgRadialExtent(e)); }
    #[inline] fn set_bg_grad_at(&mut self, x: BgCoord, y: BgCoord) {
        self.push_op(StyleOp::BgGradAtX(x));
        self.push_op(StyleOp::BgGradAtY(y));
    }
    #[inline] fn set_bg_conic(&mut self, deg: f32) { self.push_op(StyleOp::BgConic(deg)); }
    #[inline] fn set_bg_interp(&mut self, i: GradientInterp) { self.push_op(StyleOp::BgInterp(i)); }
    #[inline] fn set_bg_from_color(&mut self, c: IssColor) { self.push_op(StyleOp::BgFromColor(c)); }
    #[inline] fn set_bg_from_color_keyword(&mut self, kw: BgColorKeyword) { self.push_op(StyleOp::BgFromColorKeyword(kw)); }
    #[inline] fn set_bg_from_pos(&mut self, p: f32) { self.push_op(StyleOp::BgFromPos(p)); }
    #[inline] fn set_bg_via_color(&mut self, c: IssColor) { self.push_op(StyleOp::BgViaColor(c)); }
    #[inline] fn set_bg_via_color_keyword(&mut self, kw: BgColorKeyword) { self.push_op(StyleOp::BgViaColorKeyword(kw)); }
    #[inline] fn set_bg_via_pos(&mut self, p: f32) { self.push_op(StyleOp::BgViaPos(p)); }
    #[inline] fn set_bg_via_none(&mut self) { self.push_op(StyleOp::BgViaNone); }
    #[inline] fn set_bg_to_color(&mut self, c: IssColor) { self.push_op(StyleOp::BgToColor(c)); }
    #[inline] fn set_bg_to_color_keyword(&mut self, kw: BgColorKeyword) { self.push_op(StyleOp::BgToColorKeyword(kw)); }
    #[inline] fn set_bg_to_pos(&mut self, p: f32) { self.push_op(StyleOp::BgToPos(p)); }
    #[inline]
    fn set_bg_image_str(&mut self, value: &str) {
        self.push_op(StyleOp::BgImageStrReset);
        for chunk in value.as_bytes().chunks(10) {
            let mut bytes = [0u8; 10];
            bytes[..chunk.len()].copy_from_slice(chunk);
            self.push_op(StyleOp::BgImageStrChunk {
                len: chunk.len() as u8,
                bytes,
            });
        }
    }
    #[inline] fn set_opacity(&mut self, op: f32) { self.push_op(StyleOp::Opacity(op)); }
    #[inline]
    fn set_border_widths(&mut self, t: Option<f32>, r: Option<f32>, b: Option<f32>, l: Option<f32>) {
        if let (Some(tv), Some(rv), Some(bv), Some(lv)) = (t, r, b, l) {
            if tv == rv && rv == bv && bv == lv {
                self.push_op(StyleOp::BorderWidth { mask: 0b1111, px: tv });
                return;
            }
        }
        if let Some(v) = t { self.push_op(StyleOp::BorderWidth { mask: 0b0001, px: v }); }
        if let Some(v) = r { self.push_op(StyleOp::BorderWidth { mask: 0b0010, px: v }); }
        if let Some(v) = b { self.push_op(StyleOp::BorderWidth { mask: 0b0100, px: v }); }
        if let Some(v) = l { self.push_op(StyleOp::BorderWidth { mask: 0b1000, px: v }); }
    }
    #[inline] fn set_border_color(&mut self, c: IssColor) { self.push_op(StyleOp::BorderColor(c)); }
    #[inline] fn set_border_side_color(&mut self, mask: u8, color: IssColor) {
        self.push_op(StyleOp::BorderSideColor { mask, color });
    }
    #[inline] fn set_border_side_color_keyword(&mut self, mask: u8, kw: BorderColorKeyword) {
        self.push_op(StyleOp::BorderSideColorKeyword { mask, kw });
    }
    #[inline] fn set_border_color_keyword(&mut self, kw: BorderColorKeyword) {
        self.push_op(StyleOp::BorderColorKeyword(kw));
    }
    #[inline] fn set_border_style(&mut self, s: BorderStyle) { self.push_op(StyleOp::BorderStyle(s)); }
    #[inline]
    fn set_border_radius_corners(&mut self, corners: [Option<f32>; 4]) {
        let mut mask = 0u8;
        let mut first_val: Option<f32> = None;
        let mut same = true;
        for (i, &opt) in corners.iter().enumerate() {
            if let Some(v) = opt {
                mask |= 1u8 << i;
                match first_val {
                    None => first_val = Some(v),
                    Some(fv) if (fv - v).abs() > 1e-5 => same = false,
                    _ => {}
                }
            }
        }
        if mask == 0 {
            return;
        }
        if same {
            if let Some(px) = first_val {
                self.push_op(StyleOp::BorderRadius { mask, px });
                return;
            }
        }
        for (i, &opt) in corners.iter().enumerate() {
            if let Some(px) = opt {
                self.push_op(StyleOp::BorderRadius { mask: 1u8 << i, px });
            }
        }
    }
    #[inline] fn set_ring_width(&mut self, w: f32) { self.push_op(StyleOp::RingWidth(w)); }
    #[inline] fn set_ring_color(&mut self, c: IssColor) { self.push_op(StyleOp::RingColor(c)); }
    #[inline] fn set_divide_x(&mut self, w: f32) { self.push_op(StyleOp::DivideX(w)); }
    #[inline] fn set_divide_y(&mut self, w: f32) { self.push_op(StyleOp::DivideY(w)); }
    #[inline] fn set_divide_color(&mut self, c: IssColor) { self.push_op(StyleOp::DivideColor(c)); }
    #[inline] fn set_divide_color_keyword(&mut self, kw: BorderColorKeyword) { self.push_op(StyleOp::DivideColorKeyword(kw)); }
    #[inline] fn set_divide_style(&mut self, s: BorderStyle) { self.push_op(StyleOp::DivideStyle(s)); }
    #[inline] fn set_divide_x_reverse(&mut self) { self.push_op(StyleOp::DivideXReverse); }
    #[inline] fn set_divide_y_reverse(&mut self) { self.push_op(StyleOp::DivideYReverse); }
    #[inline] fn set_outline_width(&mut self, w: f32) { self.push_op(StyleOp::OutlineWidth(w)); }
    #[inline] fn set_outline_color(&mut self, c: OutlineColor) { self.push_op(StyleOp::OutlineColor(c)); }
    #[inline] fn set_outline_style(&mut self, s: OutlineStyle) { self.push_op(StyleOp::OutlineStyle(s)); }
    #[inline] fn set_outline_offset(&mut self, px: f32) { self.push_op(StyleOp::OutlineOffset(px)); }
    #[inline]
    fn set_font_size(&mut self, sz: f32, paired_lh: Option<f32>) {
        self.push_op(StyleOp::FontSize {
            px: sz,
            paired_lh_idx: encode_paired_line_height(paired_lh),
        });
    }
    #[inline] fn set_line_height(&mut self, lh: LineHeight) { self.push_op(StyleOp::LineHeight(lh)); }
    #[inline] fn set_font_weight(&mut self, fw: FontWeight) { self.push_op(StyleOp::FontWeight(fw)); }
    #[inline] fn set_font_family(&mut self, ff: FontFamily) { self.push_op(StyleOp::FontFamily(ff)); }
    #[inline] fn set_font_style(&mut self, fs: FontStyle) { self.push_op(StyleOp::FontStyle(fs)); }
    #[inline] fn set_font_smoothing(&mut self, fs: FontSmoothing) { self.push_op(StyleOp::FontSmoothing(fs)); }
    #[inline] fn set_font_stretch(&mut self, fs: FontStretch) { self.push_op(StyleOp::FontStretch(fs)); }
    #[inline] fn set_font_variant_numeric(&mut self, fvn: FontVariantNumeric) { self.push_op(StyleOp::FontVariantNumeric(fvn)); }
    #[inline] fn set_letter_spacing(&mut self, ls: LetterSpacing) { self.push_op(StyleOp::LetterSpacing(ls)); }
    #[inline] fn set_line_clamp(&mut self, lc: LineClamp) { self.push_op(StyleOp::LineClamp(lc)); }
    #[inline] fn set_list_style_type(&mut self, lst: ListStyleType) { self.push_op(StyleOp::ListStyleType(lst)); }
    #[inline] fn set_list_style_position(&mut self, lsp: ListStylePosition) { self.push_op(StyleOp::ListStylePosition(lsp)); }
    #[inline] fn set_list_style_image(&mut self, lsi: ListStyleImage) { self.push_op(StyleOp::ListStyleImage(lsi)); }
    #[inline] fn set_text_color(&mut self, c: IssColor) { self.push_op(StyleOp::TextColor(c)); }
    #[inline] fn set_text_color_keyword(&mut self, kw: TextColorKeyword) { self.push_op(StyleOp::TextColorKeyword(kw)); }
    #[inline] fn set_text_align(&mut self, ta: TextAlign) { self.push_op(StyleOp::TextAlign(ta)); }
    #[inline] fn set_decoration_line(&mut self, line: TextDecorationLine) { self.push_op(StyleOp::TextDecorationLine(line)); }
    #[inline] fn set_decoration_color(&mut self, c: DecorationColor) { self.push_op(StyleOp::TextDecorationColor(c)); }
    #[inline] fn set_decoration_style(&mut self, s: TextDecorationStyle) { self.push_op(StyleOp::TextDecorationStyle(s)); }
    #[inline] fn set_decoration_thickness(&mut self, t: TextDecorationThickness) { self.push_op(StyleOp::TextDecorationThickness(t)); }
    #[inline] fn set_underline_offset(&mut self, uo: TextUnderlineOffset) { self.push_op(StyleOp::TextUnderlineOffset(uo)); }
    #[inline] fn set_text_transform(&mut self, tt: TextTransform) { self.push_op(StyleOp::TextTransform(tt)); }
    #[inline] fn set_text_overflow(&mut self, to: TextOverflow) { self.push_op(StyleOp::TextOverflow(to)); }
    #[inline] fn set_text_wrap(&mut self, tw: TextWrap) { self.push_op(StyleOp::TextWrap(tw)); }
    #[inline] fn set_text_indent(&mut self, px: f32) { self.push_op(StyleOp::TextIndent(px)); }
    #[inline] fn set_tab_size(&mut self, n: u8) { self.push_op(StyleOp::TabSize(n)); }
    #[inline] fn set_vertical_align(&mut self, va: VerticalAlign) { self.push_op(StyleOp::VerticalAlign(va)); }
    #[inline] fn set_white_space(&mut self, ws: WhiteSpace) { self.push_op(StyleOp::WhiteSpace(ws)); }
    #[inline] fn set_truncate(&mut self) { self.push_op(StyleOp::Truncate); }
    #[inline] fn set_word_break(&mut self, wb: WordBreak) { self.push_op(StyleOp::WordBreak(wb)); }
    #[inline] fn set_overflow_wrap(&mut self, ow: OverflowWrap) { self.push_op(StyleOp::OverflowWrap(ow)); }
    #[inline] fn set_hyphens(&mut self, h: Hyphens) { self.push_op(StyleOp::Hyphens(h)); }
    #[inline] fn set_content_value(&mut self, cv: ContentValue) { self.push_op(StyleOp::ContentValue(cv)); }
    #[inline]
    fn set_text_str(&mut self, slot: TextStrSlot, value: &str) {
        self.push_op(StyleOp::TextStrReset(slot));
        for chunk in value.as_bytes().chunks(10) {
            let mut bytes = [0u8; 10];
            bytes[..chunk.len()].copy_from_slice(chunk);
            self.push_op(StyleOp::TextStrChunk {
                slot,
                len: chunk.len() as u8,
                bytes,
            });
        }
    }
    #[inline] fn set_shadow(&mut self, sh: ShadowPreset) { self.push_op(StyleOp::Shadow(sh)); }
    #[inline] fn set_shadow_color(&mut self, c: ShadowColor) { self.push_op(StyleOp::ShadowColor(c)); }
    #[inline] fn set_shadow_alpha(&mut self, a: f32) { self.push_op(StyleOp::ShadowAlpha(a)); }
    #[inline] fn set_shadow_custom(&mut self, s: CompactShadow) { self.push_op(StyleOp::ShadowCustom(s)); }
    #[inline] fn set_inset_shadow(&mut self, sh: InsetShadowPreset) { self.push_op(StyleOp::InsetShadow(sh)); }
    #[inline] fn set_inset_shadow_color(&mut self, c: ShadowColor) { self.push_op(StyleOp::InsetShadowColor(c)); }
    #[inline] fn set_inset_shadow_alpha(&mut self, a: f32) { self.push_op(StyleOp::InsetShadowAlpha(a)); }
    #[inline] fn set_inset_shadow_custom(&mut self, s: CompactShadow) { self.push_op(StyleOp::InsetShadowCustom(s)); }
    #[inline] fn set_ring_inset(&mut self) { self.push_op(StyleOp::RingInset); }
    #[inline] fn set_ring_color_keyword(&mut self, kw: BorderColorKeyword) { self.push_op(StyleOp::RingColorKeyword(kw)); }
    #[inline] fn set_inset_ring_width(&mut self, w: f32) { self.push_op(StyleOp::InsetRingWidth(w)); }
    #[inline] fn set_inset_ring_color(&mut self, c: ShadowColor) { self.push_op(StyleOp::InsetRingColor(c)); }
    #[inline] fn set_text_shadow(&mut self, sh: TextShadowPreset) { self.push_op(StyleOp::TextShadow(sh)); }
    #[inline] fn set_text_shadow_color(&mut self, c: ShadowColor) { self.push_op(StyleOp::TextShadowColor(c)); }
    #[inline] fn set_text_shadow_alpha(&mut self, a: f32) { self.push_op(StyleOp::TextShadowAlpha(a)); }
    #[inline] fn set_text_shadow_custom(&mut self, s: CompactShadow) { self.push_op(StyleOp::TextShadowCustom(s)); }
    #[inline] fn set_mix_blend_mode(&mut self, m: MixBlendMode) { self.push_op(StyleOp::MixBlendMode(m)); }
    #[inline] fn set_bg_blend_mode(&mut self, m: BgBlendMode) { self.push_op(StyleOp::BgBlendMode(m)); }
    #[inline] fn set_mask_clip(&mut self, c: MaskClip) { self.push_op(StyleOp::MaskClip(c)); }
    #[inline] fn set_mask_composite(&mut self, c: MaskComposite) { self.push_op(StyleOp::MaskComposite(c)); }
    #[inline] fn set_mask_mode(&mut self, m: MaskMode) { self.push_op(StyleOp::MaskMode(m)); }
    #[inline] fn set_mask_origin(&mut self, o: MaskOrigin) { self.push_op(StyleOp::MaskOrigin(o)); }
    #[inline] fn set_mask_pos_preset(&mut self, p: BgPositionPreset) { self.push_op(StyleOp::MaskPosPreset(p)); }
    #[inline] fn set_mask_pos_coords(&mut self, x: BgCoord, y: BgCoord) {
        self.push_op(StyleOp::MaskPosX(x));
        self.push_op(StyleOp::MaskPosY(y));
    }
    #[inline] fn set_mask_repeat(&mut self, r: MaskRepeat) { self.push_op(StyleOp::MaskRepeat(r)); }
    #[inline] fn set_mask_size_preset(&mut self, p: BgSizePreset) { self.push_op(StyleOp::MaskSizePreset(p)); }
    #[inline] fn set_mask_size_custom(&mut self, w: BgSizeDim, h: BgSizeDim) {
        self.push_op(StyleOp::MaskSizeX(w));
        self.push_op(StyleOp::MaskSizeY(h));
    }
    #[inline] fn set_mask_type(&mut self, t: MaskType) { self.push_op(StyleOp::MaskType(t)); }
    #[inline] fn set_mask_none(&mut self) { self.push_op(StyleOp::MaskNone); }
    #[inline] fn set_mask_linear_angle(&mut self, deg: f32) { self.push_op(StyleOp::MaskLinearAngle(deg)); }
    #[inline] fn set_mask_radial(&mut self) { self.push_op(StyleOp::MaskRadial); }
    #[inline] fn set_mask_radial_shape(&mut self, s: RadialShape) { self.push_op(StyleOp::MaskRadialShape(s)); }
    #[inline] fn set_mask_radial_extent(&mut self, e: RadialExtent) { self.push_op(StyleOp::MaskRadialExtent(e)); }
    #[inline] fn set_mask_radial_at(&mut self, x: BgCoord, y: BgCoord) {
        self.push_op(StyleOp::MaskRadialAtX(x));
        self.push_op(StyleOp::MaskRadialAtY(y));
    }
    #[inline] fn set_mask_conic_angle(&mut self, deg: f32) { self.push_op(StyleOp::MaskConicAngle(deg)); }
    #[inline] fn set_mask_stop_color(&mut self, mask: u8, is_to: bool, color: IssColor) {
        self.push_op(StyleOp::MaskStopColor { mask, is_to, color });
    }
    #[inline] fn set_mask_stop_pos(&mut self, mask: u8, is_to: bool, is_px: bool, val: f32) {
        self.push_op(StyleOp::MaskStopPos { mask, is_to, is_px, val });
    }
    #[inline] fn set_filter_none(&mut self) { self.push_op(StyleOp::FilterNone); }
    #[inline] fn set_filter_blur(&mut self, px: f32) { self.push_op(StyleOp::FilterBlur(px)); }
    #[inline] fn set_filter_blur_none(&mut self) { self.push_op(StyleOp::FilterBlurNone); }
    #[inline] fn set_filter_brightness(&mut self, f: f32) { self.push_op(StyleOp::FilterBrightness(f)); }
    #[inline] fn set_filter_contrast(&mut self, f: f32) { self.push_op(StyleOp::FilterContrast(f)); }
    #[inline] fn set_filter_drop_shadow(&mut self, p: DropShadowPreset) { self.push_op(StyleOp::FilterDropShadow(p)); }
    #[inline] fn set_filter_drop_shadow_color(&mut self, c: ShadowColor) { self.push_op(StyleOp::FilterDropShadowColor(c)); }
    #[inline] fn set_filter_drop_shadow_alpha(&mut self, a: f32) { self.push_op(StyleOp::FilterDropShadowAlpha(a)); }
    #[inline] fn set_filter_drop_shadow_custom(&mut self, s: CompactShadow) { self.push_op(StyleOp::FilterDropShadowCustom(s)); }
    #[inline] fn set_filter_grayscale(&mut self, f: f32) { self.push_op(StyleOp::FilterGrayscale(f)); }
    #[inline] fn set_filter_hue_rotate(&mut self, deg: f32) { self.push_op(StyleOp::FilterHueRotate(deg)); }
    #[inline] fn set_filter_invert(&mut self, f: f32) { self.push_op(StyleOp::FilterInvert(f)); }
    #[inline] fn set_filter_saturate(&mut self, f: f32) { self.push_op(StyleOp::FilterSaturate(f)); }
    #[inline] fn set_filter_sepia(&mut self, f: f32) { self.push_op(StyleOp::FilterSepia(f)); }
    #[inline] fn set_backdrop_filter_none(&mut self) { self.push_op(StyleOp::BackdropFilterNone); }
    #[inline] fn set_backdrop_blur(&mut self, px: f32) { self.push_op(StyleOp::BackdropBlur(px)); }
    #[inline] fn set_backdrop_blur_none(&mut self) { self.push_op(StyleOp::BackdropBlurNone); }
    #[inline] fn set_backdrop_brightness(&mut self, f: f32) { self.push_op(StyleOp::BackdropBrightness(f)); }
    #[inline] fn set_backdrop_contrast(&mut self, f: f32) { self.push_op(StyleOp::BackdropContrast(f)); }
    #[inline] fn set_backdrop_grayscale(&mut self, f: f32) { self.push_op(StyleOp::BackdropGrayscale(f)); }
    #[inline] fn set_backdrop_hue_rotate(&mut self, deg: f32) { self.push_op(StyleOp::BackdropHueRotate(deg)); }
    #[inline] fn set_backdrop_invert(&mut self, f: f32) { self.push_op(StyleOp::BackdropInvert(f)); }
    #[inline] fn set_backdrop_opacity(&mut self, f: f32) { self.push_op(StyleOp::BackdropOpacity(f)); }
    #[inline] fn set_backdrop_saturate(&mut self, f: f32) { self.push_op(StyleOp::BackdropSaturate(f)); }
    #[inline] fn set_backdrop_sepia(&mut self, f: f32) { self.push_op(StyleOp::BackdropSepia(f)); }
    #[inline]
    fn apply_glass(&mut self, preset: &str) -> bool {
        apply_glass_preset_sink(self, preset)
    }
}

impl StyleSink for IssStyle {
    #[inline]
    fn push_op(&mut self, op: StyleOp) {
        self.apply_op(op);
    }

    #[inline]
    fn push_variant_op(&mut self, key: VariantKey, op: StyleOp) {
        self.variants.push(VariantEntry { key, op });
    }
}

/// Batch sink used by [`parse_classes`] to defer `recompute_features()` until all tokens finish.
struct BatchSink<'a>(&'a mut IssStyle);

impl<'a> StyleSink for BatchSink<'a> {
    #[inline]
    fn push_op(&mut self, op: StyleOp) {
        self.0.apply_op_raw(op);
    }

    #[inline]
    fn push_variant_op(&mut self, key: VariantKey, op: StyleOp) {
        self.0.variants.push(VariantEntry { key, op });
    }
}

/// Dual sink for base `!important` tokens when conditional variants are also present:
/// updates base storage AND records a `VariantKey::IMPORTANT` override so `p-4!` beats `md:p-8`.
struct BaseImportantSink<'a>(&'a mut IssStyle);

impl<'a> StyleSink for BaseImportantSink<'a> {
    #[inline]
    fn push_op(&mut self, op: StyleOp) {
        self.0.apply_op_raw(op);
        self.0.variants.push(VariantEntry {
            key: VariantKey::IMPORTANT,
            op,
        });
    }

    #[inline]
    fn push_variant_op(&mut self, sub_key: VariantKey, op: StyleOp) {
        self.0.variants.push(VariantEntry {
            key: sub_key.union(VariantKey::IMPORTANT),
            op,
        });
    }
}

struct VariantSink<'a> {
    key: VariantKey,
    style: &'a mut IssStyle,
}

impl<'a> StyleSink for VariantSink<'a> {
    #[inline]
    fn push_op(&mut self, op: StyleOp) {
        self.style.variants.push(VariantEntry { key: self.key, op });
    }

    #[inline]
    fn push_variant_op(&mut self, sub_key: VariantKey, op: StyleOp) {
        self.style.variants.push(VariantEntry {
            key: self.key.union(sub_key),
            op,
        });
    }
}

/// Parses a whitespace-separated list of Tailwind CSS v4 utility classes into an [`IssStyle`].
///
/// Supports both Tailwind v4 trailing `!` (`bg-red-500!`, `md:p-4!`) and Tailwind v3 leading `!`
/// (`!bg-red-500`, `md:!p-4`) important modifiers, stacked responsive/dark/interactive variants
/// across all 15 Tailwind CSS v4 sections, and bracket-safe arbitrary values.
pub fn parse_classes(input: &str) -> Result<IssStyle, ParseError> {
    let mut style = IssStyle::EMPTY;

    if !input.contains('!') {
        for token in input.split_whitespace() {
            let (key, util, _) = parse_token_header(token)?;
            apply_parsed_token(&mut style, key, util, token, false, false)?;
        }
        style.recompute_features();
        return Ok(style);
    }

    let mut parsed: Vec<(VariantKey, &str, bool, &str)> = Vec::new();
    let mut has_any_variant = false;
    for token in input.split_whitespace() {
        let (key, util, important) = parse_token_header(token)?;
        if key != VariantKey::BASE {
            has_any_variant = true;
        }
        parsed.push((key, util, important, token));
    }

    // Pass 1: apply non-important tokens in source order.
    for &(key, util, important, raw) in &parsed {
        if !important {
            apply_parsed_token(&mut style, key, util, raw, false, has_any_variant)?;
        }
    }
    // Pass 2: apply `!important` tokens so they take cascade precedence over non-important utilities.
    for &(key, util, important, raw) in &parsed {
        if important {
            apply_parsed_token(&mut style, key, util, raw, true, has_any_variant)?;
        }
    }

    style.recompute_features();
    Ok(style)
}

fn parse_variant_prefix(prefix: &str) -> Option<VariantKey> {
    match prefix {
        "sm" => Some(VariantKey::SM),
        "md" => Some(VariantKey::MD),
        "lg" => Some(VariantKey::LG),
        "xl" => Some(VariantKey::XL),
        "2xl" => Some(VariantKey::XXL),
        "dark" => Some(VariantKey::DARK),
        "hover" => Some(VariantKey::HOVER),
        "active" => Some(VariantKey::ACTIVE),
        "focus" => Some(VariantKey::FOCUS),
        "focus-visible" => Some(VariantKey::FOCUS_VISIBLE),
        "disabled" => Some(VariantKey::DISABLED),
        _ => None,
    }
}

fn split_variant_colon(s: &str) -> Option<(&str, &str)> {
    let mut depth: i32 = 0;
    for (idx, b) in s.bytes().enumerate() {
        match b {
            b'[' | b'(' => depth += 1,
            b']' | b')' => depth = depth.saturating_sub(1),
            b':' if depth == 0 => return Some((&s[..idx], &s[idx + 1..])),
            _ => {}
        }
    }
    None
}

fn parse_token_header(raw_token: &str) -> Result<(VariantKey, &str, bool), ParseError> {
    let mut key = VariantKey::BASE;
    let mut rest = raw_token;

    while let Some((prefix, next)) = split_variant_colon(rest) {
        if next.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        let Some(flag) = parse_variant_prefix(prefix) else {
            return Err(ParseError::unknown(raw_token));
        };
        if key.contains(flag) {
            return Err(ParseError::unknown(raw_token));
        }
        key = key.union(flag);
        rest = next;
    }

    // Tailwind v4 trailing `!` (`bg-red-500!`, `md:p-4!`) or v3 leading `!` (`!bg-red-500`, `md:!p-4`).
    let (important, util) = if let Some(stripped) = rest.strip_suffix('!') {
        if stripped.is_empty() || stripped.starts_with('!') || stripped.ends_with('!') {
            return Err(ParseError::unknown(raw_token));
        }
        (true, stripped)
    } else if let Some(stripped) = rest.strip_prefix('!') {
        if stripped.is_empty() || stripped.starts_with('!') || stripped.ends_with('!') {
            return Err(ParseError::unknown(raw_token));
        }
        (true, stripped)
    } else {
        (false, rest)
    };

    Ok((key, util, important))
}

fn apply_parsed_token(
    style: &mut IssStyle,
    key: VariantKey,
    util: &str,
    raw_token: &str,
    important: bool,
    has_any_variant: bool,
) -> Result<(), ParseError> {
    if key == VariantKey::BASE {
        if important && has_any_variant {
            let mut sink = BaseImportantSink(style);
            return apply_base_token(&mut sink, util, raw_token);
        }
        let mut sink = BatchSink(style);
        return apply_base_token(&mut sink, util, raw_token);
    }

    let eff_key = if important {
        key.union(VariantKey::IMPORTANT)
    } else {
        key
    };
    let mut sink = VariantSink { key: eff_key, style };
    apply_base_token(&mut sink, util, raw_token)
}

/// Applies ISS Desktop Extension glass presets (calibrated for `wgpu` linear-sRGB compositing).
pub(crate) fn apply_glass_preset_sink<T: StyleSink + ?Sized>(sink: &mut T, preset: &str) -> bool {
    match preset {
        "glass-sheet-dark" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(8, 10, 18, 143)));
            true
        }
        "glass-sheet-light" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(255, 255, 255, 6)));
            true
        }
        "glass-sidebar" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(4, 6, 14, 87)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 16.0 });
            true
        }
        "glass-pane-dark" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(220, 228, 255, 8)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 16.0 });
            true
        }
        "glass-pane-light" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(255, 255, 255, 29)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 16.0 });
            true
        }
        "glass-card-dark" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(220, 228, 255, 10)));
            sink.push_op(StyleOp::BorderWidth { mask: 0b1111, px: 1.0 });
            sink.push_op(StyleOp::BorderColor(IssColor::rgba(255, 255, 255, 26)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 12.0 });
            true
        }
        "glass-card-light" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(255, 255, 255, 36)));
            sink.push_op(StyleOp::BorderWidth { mask: 0b1111, px: 1.0 });
            sink.push_op(StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 23)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 12.0 });
            true
        }
        "glass-input-dark" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(6, 8, 14, 87)));
            sink.push_op(StyleOp::BorderWidth { mask: 0b1111, px: 1.0 });
            sink.push_op(StyleOp::BorderColor(IssColor::rgba(255, 255, 255, 36)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 10.0 });
            sink.push_op(StyleOp::TextColor(IssColor::rgba(245, 245, 248, 255)));
            sink.push_variant_op(VariantKey::HOVER, StyleOp::Bg(IssColor::rgba(6, 8, 14, 107)));
            sink.push_variant_op(VariantKey::HOVER, StyleOp::BorderColor(IssColor::rgba(255, 255, 255, 56)));
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::Bg(IssColor::rgba(6, 8, 14, 122)));
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::BorderWidth { mask: 0b1111, px: 1.25 });
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::BorderColor(IssColor::rgba(245, 224, 39, 166)));
            sink.push_variant_op(VariantKey::DISABLED, StyleOp::Bg(IssColor::rgba(6, 8, 14, 56)));
            sink.push_variant_op(VariantKey::DISABLED, StyleOp::BorderColor(IssColor::rgba(255, 255, 255, 20)));
            true
        }
        "glass-input-light" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(255, 255, 255, 46)));
            sink.push_op(StyleOp::BorderWidth { mask: 0b1111, px: 1.0 });
            sink.push_op(StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 31)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 10.0 });
            sink.push_op(StyleOp::TextColor(IssColor::rgba(20, 20, 26, 255)));
            sink.push_variant_op(VariantKey::HOVER, StyleOp::Bg(IssColor::rgba(255, 255, 255, 71)));
            sink.push_variant_op(VariantKey::HOVER, StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 46)));
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::Bg(IssColor::rgba(255, 255, 255, 92)));
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 66)));
            sink.push_variant_op(VariantKey::DISABLED, StyleOp::Bg(IssColor::rgba(255, 255, 255, 31)));
            sink.push_variant_op(VariantKey::DISABLED, StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 20)));
            true
        }
        _ => false,
    }
}

fn apply_base_token<T: StyleSink>(
    style: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    // ISS Desktop Glass Extensions (opt-in)
    if token.starts_with("glass-") && style.apply_glass(token) {
        return Ok(());
    }

    // Exact standalone keywords first
    match token {
        "box-border" => {
            style.set_box_sizing(BoxSizing::Border);
            return Ok(());
        }
        "box-content" => {
            style.set_box_sizing(BoxSizing::Content);
            return Ok(());
        }
        "block" => {
            style.set_display(Display::Block);
            return Ok(());
        }
        "inline-block" => {
            style.set_display(Display::InlineBlock);
            return Ok(());
        }
        "inline" => {
            style.set_display(Display::Inline);
            return Ok(());
        }
        "flex" => {
            style.set_display(Display::Flex);
            return Ok(());
        }
        "inline-flex" => {
            style.set_display(Display::InlineFlex);
            return Ok(());
        }
        "flex-row" => {
            style.set_flex_direction(FlexDirection::Row);
            return Ok(());
        }
        "flex-row-reverse" => {
            style.set_flex_direction(FlexDirection::RowReverse);
            return Ok(());
        }
        "flex-col" => {
            style.set_flex_direction(FlexDirection::Col);
            return Ok(());
        }
        "flex-col-reverse" => {
            style.set_flex_direction(FlexDirection::ColReverse);
            return Ok(());
        }
        "flex-nowrap" => {
            style.set_flex_wrap(FlexWrap::Nowrap);
            return Ok(());
        }
        "flex-wrap" => {
            style.set_flex_wrap(FlexWrap::Wrap);
            return Ok(());
        }
        "flex-wrap-reverse" => {
            style.set_flex_wrap(FlexWrap::WrapReverse);
            return Ok(());
        }
        "flex-1" => {
            style.set_flex_shorthand(1.0, 1.0, IssLength::Percent(0.0));
            return Ok(());
        }
        "flex-auto" => {
            style.set_flex_shorthand(1.0, 1.0, IssLength::Auto);
            return Ok(());
        }
        "flex-initial" => {
            style.set_flex_shorthand(0.0, 1.0, IssLength::Auto);
            return Ok(());
        }
        "flex-none" => {
            style.set_flex_shorthand(0.0, 0.0, IssLength::Auto);
            return Ok(());
        }
        "grow" => {
            style.set_flex_grow(1.0);
            return Ok(());
        }
        "shrink" => {
            style.set_flex_shrink(1.0);
            return Ok(());
        }
        "order-first" => {
            style.set_order(-9999);
            return Ok(());
        }
        "order-last" => {
            style.set_order(9999);
            return Ok(());
        }
        "order-none" => {
            style.set_order(0);
            return Ok(());
        }
        "col-auto" => {
            style.set_grid_col(Some(GridLine::Auto), Some(GridLine::Auto));
            return Ok(());
        }
        "col-span-full" => {
            style.set_grid_col(Some(GridLine::Line(1)), Some(GridLine::Line(-1)));
            return Ok(());
        }
        "col-start-auto" => {
            style.set_grid_col(Some(GridLine::Auto), None);
            return Ok(());
        }
        "col-end-auto" => {
            style.set_grid_col(None, Some(GridLine::Auto));
            return Ok(());
        }
        "row-auto" => {
            style.set_grid_row(Some(GridLine::Auto), Some(GridLine::Auto));
            return Ok(());
        }
        "row-span-full" => {
            style.set_grid_row(Some(GridLine::Line(1)), Some(GridLine::Line(-1)));
            return Ok(());
        }
        "row-start-auto" => {
            style.set_grid_row(Some(GridLine::Auto), None);
            return Ok(());
        }
        "row-end-auto" => {
            style.set_grid_row(None, Some(GridLine::Auto));
            return Ok(());
        }
        "grid-flow-row" => {
            style.set_grid_auto_flow(GridAutoFlow::Row);
            return Ok(());
        }
        "grid-flow-col" => {
            style.set_grid_auto_flow(GridAutoFlow::Col);
            return Ok(());
        }
        "grid-flow-dense" => {
            style.set_grid_auto_flow(GridAutoFlow::Dense);
            return Ok(());
        }
        "grid-flow-row-dense" => {
            style.set_grid_auto_flow(GridAutoFlow::RowDense);
            return Ok(());
        }
        "grid-flow-col-dense" => {
            style.set_grid_auto_flow(GridAutoFlow::ColDense);
            return Ok(());
        }
        "auto-cols-auto" => {
            style.set_grid_auto_columns(GridTrack::Auto);
            return Ok(());
        }
        "auto-cols-min" => {
            style.set_grid_auto_columns(GridTrack::MinContent);
            return Ok(());
        }
        "auto-cols-max" => {
            style.set_grid_auto_columns(GridTrack::MaxContent);
            return Ok(());
        }
        "auto-cols-fr" => {
            style.set_grid_auto_columns(GridTrack::MinMax(
                GridTrackBound::Px(0.0),
                GridTrackBound::Fr(1.0),
            ));
            return Ok(());
        }
        "auto-rows-auto" => {
            style.set_grid_auto_rows(GridTrack::Auto);
            return Ok(());
        }
        "auto-rows-min" => {
            style.set_grid_auto_rows(GridTrack::MinContent);
            return Ok(());
        }
        "auto-rows-max" => {
            style.set_grid_auto_rows(GridTrack::MaxContent);
            return Ok(());
        }
        "auto-rows-fr" => {
            style.set_grid_auto_rows(GridTrack::MinMax(
                GridTrackBound::Px(0.0),
                GridTrackBound::Fr(1.0),
            ));
            return Ok(());
        }
        "grid" => {
            style.set_display(Display::Grid);
            return Ok(());
        }
        "inline-grid" => {
            style.set_display(Display::InlineGrid);
            return Ok(());
        }
        "contents" => {
            style.set_display(Display::Contents);
            return Ok(());
        }
        "hidden" => {
            style.set_display(Display::None);
            return Ok(());
        }
        "visible" => {
            style.set_visibility(Visibility::Visible);
            return Ok(());
        }
        "invisible" => {
            style.set_visibility(Visibility::Hidden);
            return Ok(());
        }
        "collapse" => {
            style.set_visibility(Visibility::Collapse);
            return Ok(());
        }
        "float-none" => {
            style.set_float(Float::None);
            return Ok(());
        }
        "float-left" => {
            style.set_float(Float::Left);
            return Ok(());
        }
        "float-right" => {
            style.set_float(Float::Right);
            return Ok(());
        }
        "float-start" => {
            style.set_float(Float::Start);
            return Ok(());
        }
        "float-end" => {
            style.set_float(Float::End);
            return Ok(());
        }
        "clear-none" => {
            style.set_clear(Clear::None);
            return Ok(());
        }
        "clear-left" => {
            style.set_clear(Clear::Left);
            return Ok(());
        }
        "clear-right" => {
            style.set_clear(Clear::Right);
            return Ok(());
        }
        "clear-both" => {
            style.set_clear(Clear::Both);
            return Ok(());
        }
        "clear-start" => {
            style.set_clear(Clear::Start);
            return Ok(());
        }
        "clear-end" => {
            style.set_clear(Clear::End);
            return Ok(());
        }
        "isolate" => {
            style.set_isolation(Isolation::Isolate);
            return Ok(());
        }
        "isolation-auto" => {
            style.set_isolation(Isolation::Auto);
            return Ok(());
        }
        "object-contain" => {
            style.set_object_fit(ObjectFit::Contain);
            return Ok(());
        }
        "object-cover" => {
            style.set_object_fit(ObjectFit::Cover);
            return Ok(());
        }
        "object-fill" => {
            style.set_object_fit(ObjectFit::Fill);
            return Ok(());
        }
        "object-none" => {
            style.set_object_fit(ObjectFit::None);
            return Ok(());
        }
        "object-scale-down" => {
            style.set_object_fit(ObjectFit::ScaleDown);
            return Ok(());
        }
        "object-center" => {
            style.set_object_position(ObjectPosition::Center);
            return Ok(());
        }
        "object-top" => {
            style.set_object_position(ObjectPosition::Top);
            return Ok(());
        }
        "object-bottom" => {
            style.set_object_position(ObjectPosition::Bottom);
            return Ok(());
        }
        "object-left" => {
            style.set_object_position(ObjectPosition::Left);
            return Ok(());
        }
        "object-right" => {
            style.set_object_position(ObjectPosition::Right);
            return Ok(());
        }
        "object-top-left" | "object-left-top" => {
            style.set_object_position(ObjectPosition::TopLeft);
            return Ok(());
        }
        "object-top-right" | "object-right-top" => {
            style.set_object_position(ObjectPosition::TopRight);
            return Ok(());
        }
        "object-bottom-left" | "object-left-bottom" => {
            style.set_object_position(ObjectPosition::BottomLeft);
            return Ok(());
        }
        "object-bottom-right" | "object-right-bottom" => {
            style.set_object_position(ObjectPosition::BottomRight);
            return Ok(());
        }
        "items-start" => {
            style.set_align_items(AlignItems::Start);
            return Ok(());
        }
        "items-end" => {
            style.set_align_items(AlignItems::End);
            return Ok(());
        }
        "items-center" => {
            style.set_align_items(AlignItems::Center);
            return Ok(());
        }
        "items-baseline" => {
            style.set_align_items(AlignItems::Baseline);
            return Ok(());
        }
        "items-stretch" => {
            style.set_align_items(AlignItems::Stretch);
            return Ok(());
        }
        "self-auto" => {
            style.set_align_self(AlignSelf::Auto);
            return Ok(());
        }
        "self-start" => {
            style.set_align_self(AlignSelf::Start);
            return Ok(());
        }
        "self-end" => {
            style.set_align_self(AlignSelf::End);
            return Ok(());
        }
        "self-center" => {
            style.set_align_self(AlignSelf::Center);
            return Ok(());
        }
        "self-stretch" => {
            style.set_align_self(AlignSelf::Stretch);
            return Ok(());
        }
        "self-baseline" => {
            style.set_align_self(AlignSelf::Baseline);
            return Ok(());
        }
        "content-normal" => {
            style.set_align_content(AlignContent::Normal);
            return Ok(());
        }
        "content-center" => {
            style.set_align_content(AlignContent::Center);
            return Ok(());
        }
        "content-start" => {
            style.set_align_content(AlignContent::Start);
            return Ok(());
        }
        "content-end" => {
            style.set_align_content(AlignContent::End);
            return Ok(());
        }
        "content-between" => {
            style.set_align_content(AlignContent::Between);
            return Ok(());
        }
        "content-around" => {
            style.set_align_content(AlignContent::Around);
            return Ok(());
        }
        "content-evenly" => {
            style.set_align_content(AlignContent::Evenly);
            return Ok(());
        }
        "content-stretch" => {
            style.set_align_content(AlignContent::Stretch);
            return Ok(());
        }
        "content-baseline" => {
            style.set_align_content(AlignContent::Baseline);
            return Ok(());
        }
        "justify-normal" => {
            style.set_justify_content(JustifyContent::Normal);
            return Ok(());
        }
        "justify-start" => {
            style.set_justify_content(JustifyContent::Start);
            return Ok(());
        }
        "justify-end" => {
            style.set_justify_content(JustifyContent::End);
            return Ok(());
        }
        "justify-center" => {
            style.set_justify_content(JustifyContent::Center);
            return Ok(());
        }
        "justify-between" => {
            style.set_justify_content(JustifyContent::Between);
            return Ok(());
        }
        "justify-around" => {
            style.set_justify_content(JustifyContent::Around);
            return Ok(());
        }
        "justify-evenly" => {
            style.set_justify_content(JustifyContent::Evenly);
            return Ok(());
        }
        "justify-stretch" => {
            style.set_justify_content(JustifyContent::Stretch);
            return Ok(());
        }
        "justify-items-start" => {
            style.set_justify_items(JustifyItems::Start);
            return Ok(());
        }
        "justify-items-end" => {
            style.set_justify_items(JustifyItems::End);
            return Ok(());
        }
        "justify-items-center" => {
            style.set_justify_items(JustifyItems::Center);
            return Ok(());
        }
        "justify-items-stretch" => {
            style.set_justify_items(JustifyItems::Stretch);
            return Ok(());
        }
        "justify-items-normal" => {
            style.set_justify_items(JustifyItems::Normal);
            return Ok(());
        }
        "justify-self-auto" => {
            style.set_justify_self(JustifySelf::Auto);
            return Ok(());
        }
        "justify-self-start" => {
            style.set_justify_self(JustifySelf::Start);
            return Ok(());
        }
        "justify-self-end" => {
            style.set_justify_self(JustifySelf::End);
            return Ok(());
        }
        "justify-self-center" => {
            style.set_justify_self(JustifySelf::Center);
            return Ok(());
        }
        "justify-self-stretch" => {
            style.set_justify_self(JustifySelf::Stretch);
            return Ok(());
        }
        "place-content-center" => {
            style.set_align_content(AlignContent::Center);
            style.set_justify_content(JustifyContent::Center);
            return Ok(());
        }
        "place-content-start" => {
            style.set_align_content(AlignContent::Start);
            style.set_justify_content(JustifyContent::Start);
            return Ok(());
        }
        "place-content-end" => {
            style.set_align_content(AlignContent::End);
            style.set_justify_content(JustifyContent::End);
            return Ok(());
        }
        "place-content-between" => {
            style.set_align_content(AlignContent::Between);
            style.set_justify_content(JustifyContent::Between);
            return Ok(());
        }
        "place-content-around" => {
            style.set_align_content(AlignContent::Around);
            style.set_justify_content(JustifyContent::Around);
            return Ok(());
        }
        "place-content-evenly" => {
            style.set_align_content(AlignContent::Evenly);
            style.set_justify_content(JustifyContent::Evenly);
            return Ok(());
        }
        "place-content-baseline" => {
            style.set_align_content(AlignContent::Baseline);
            style.set_justify_content(JustifyContent::Start);
            return Ok(());
        }
        "place-content-stretch" => {
            style.set_align_content(AlignContent::Stretch);
            style.set_justify_content(JustifyContent::Stretch);
            return Ok(());
        }
        "place-items-start" => {
            style.set_align_items(AlignItems::Start);
            style.set_justify_items(JustifyItems::Start);
            return Ok(());
        }
        "place-items-end" => {
            style.set_align_items(AlignItems::End);
            style.set_justify_items(JustifyItems::End);
            return Ok(());
        }
        "place-items-center" => {
            style.set_align_items(AlignItems::Center);
            style.set_justify_items(JustifyItems::Center);
            return Ok(());
        }
        "place-items-baseline" => {
            style.set_align_items(AlignItems::Baseline);
            style.set_justify_items(JustifyItems::Start);
            return Ok(());
        }
        "place-items-stretch" => {
            style.set_align_items(AlignItems::Stretch);
            style.set_justify_items(JustifyItems::Stretch);
            return Ok(());
        }
        "place-self-auto" => {
            style.set_align_self(AlignSelf::Auto);
            style.set_justify_self(JustifySelf::Auto);
            return Ok(());
        }
        "place-self-start" => {
            style.set_align_self(AlignSelf::Start);
            style.set_justify_self(JustifySelf::Start);
            return Ok(());
        }
        "place-self-end" => {
            style.set_align_self(AlignSelf::End);
            style.set_justify_self(JustifySelf::End);
            return Ok(());
        }
        "place-self-center" => {
            style.set_align_self(AlignSelf::Center);
            style.set_justify_self(JustifySelf::Center);
            return Ok(());
        }
        "place-self-stretch" => {
            style.set_align_self(AlignSelf::Stretch);
            style.set_justify_self(JustifySelf::Stretch);
            return Ok(());
        }
        "mx-auto" => {
            style.set_margin_x_auto();
            return Ok(());
        }
        "my-auto" => {
            style.set_margin_auto(0b0101);
            return Ok(());
        }
        "m-auto" => {
            style.set_margin_auto(0b1111);
            return Ok(());
        }
        "mt-auto" => {
            style.set_margin_auto(0b0001);
            return Ok(());
        }
        "mr-auto" | "me-auto" => {
            style.set_margin_auto(0b0010);
            return Ok(());
        }
        "mb-auto" => {
            style.set_margin_auto(0b0100);
            return Ok(());
        }
        "ml-auto" | "ms-auto" => {
            style.set_margin_auto(0b1000);
            return Ok(());
        }
        "space-x-reverse" => {
            style.set_space_x_reverse();
            return Ok(());
        }
        "space-y-reverse" => {
            style.set_space_y_reverse();
            return Ok(());
        }
        "static" => {
            style.set_position(Position::Static);
            return Ok(());
        }
        "relative" => {
            style.set_position(Position::Relative);
            return Ok(());
        }
        "absolute" => {
            style.set_position(Position::Absolute);
            return Ok(());
        }
        "fixed" => {
            style.set_position(Position::Fixed);
            return Ok(());
        }
        "sticky" => {
            style.set_position(Position::Sticky);
            return Ok(());
        }
        "overflow-hidden" => {
            style.set_overflow(Some(Overflow::Hidden), Some(Overflow::Hidden));
            return Ok(());
        }
        "overflow-clip" => {
            style.set_overflow(Some(Overflow::Clip), Some(Overflow::Clip));
            return Ok(());
        }
        "overflow-visible" => {
            style.set_overflow(Some(Overflow::Visible), Some(Overflow::Visible));
            return Ok(());
        }
        "overflow-auto" => {
            style.set_overflow(Some(Overflow::Auto), Some(Overflow::Auto));
            return Ok(());
        }
        "overflow-scroll" => {
            style.set_overflow(Some(Overflow::Scroll), Some(Overflow::Scroll));
            return Ok(());
        }
        "overflow-x-auto" => {
            style.set_overflow(Some(Overflow::Auto), None);
            return Ok(());
        }
        "overflow-y-auto" => {
            style.set_overflow(None, Some(Overflow::Auto));
            return Ok(());
        }
        "overflow-x-hidden" => {
            style.set_overflow(Some(Overflow::Hidden), None);
            return Ok(());
        }
        "overflow-y-hidden" => {
            style.set_overflow(None, Some(Overflow::Hidden));
            return Ok(());
        }
        "overflow-x-clip" => {
            style.set_overflow(Some(Overflow::Clip), None);
            return Ok(());
        }
        "overflow-y-clip" => {
            style.set_overflow(None, Some(Overflow::Clip));
            return Ok(());
        }
        "overflow-x-visible" => {
            style.set_overflow(Some(Overflow::Visible), None);
            return Ok(());
        }
        "overflow-y-visible" => {
            style.set_overflow(None, Some(Overflow::Visible));
            return Ok(());
        }
        "overflow-x-scroll" => {
            style.set_overflow(Some(Overflow::Scroll), None);
            return Ok(());
        }
        "overflow-y-scroll" => {
            style.set_overflow(None, Some(Overflow::Scroll));
            return Ok(());
        }
        "overscroll-auto" => {
            style.set_overscroll(Some(OverscrollBehavior::Auto), Some(OverscrollBehavior::Auto));
            return Ok(());
        }
        "overscroll-contain" => {
            style.set_overscroll(
                Some(OverscrollBehavior::Contain),
                Some(OverscrollBehavior::Contain),
            );
            return Ok(());
        }
        "overscroll-none" => {
            style.set_overscroll(Some(OverscrollBehavior::None), Some(OverscrollBehavior::None));
            return Ok(());
        }
        "overscroll-x-auto" => {
            style.set_overscroll(Some(OverscrollBehavior::Auto), None);
            return Ok(());
        }
        "overscroll-x-contain" => {
            style.set_overscroll(Some(OverscrollBehavior::Contain), None);
            return Ok(());
        }
        "overscroll-x-none" => {
            style.set_overscroll(Some(OverscrollBehavior::None), None);
            return Ok(());
        }
        "overscroll-y-auto" => {
            style.set_overscroll(None, Some(OverscrollBehavior::Auto));
            return Ok(());
        }
        "overscroll-y-contain" => {
            style.set_overscroll(None, Some(OverscrollBehavior::Contain));
            return Ok(());
        }
        "overscroll-y-none" => {
            style.set_overscroll(None, Some(OverscrollBehavior::None));
            return Ok(());
        }
        "border" => {
            style.set_border_widths(Some(1.0), Some(1.0), Some(1.0), Some(1.0));
            return Ok(());
        }
        "border-t" => {
            style.set_border_widths(Some(1.0), None, None, None);
            return Ok(());
        }
        "border-r" => {
            style.set_border_widths(None, Some(1.0), None, None);
            return Ok(());
        }
        "border-b" => {
            style.set_border_widths(None, None, Some(1.0), None);
            return Ok(());
        }
        "border-l" => {
            style.set_border_widths(None, None, None, Some(1.0));
            return Ok(());
        }
        "border-x" => {
            style.set_border_widths(None, Some(1.0), None, Some(1.0));
            return Ok(());
        }
        "border-y" => {
            style.set_border_widths(Some(1.0), None, Some(1.0), None);
            return Ok(());
        }
        "border-s" => {
            style.set_border_widths(None, None, None, Some(1.0));
            return Ok(());
        }
        "border-e" => {
            style.set_border_widths(None, Some(1.0), None, None);
            return Ok(());
        }
        "border-solid" => {
            style.set_border_style(BorderStyle::Solid);
            return Ok(());
        }
        "border-dashed" => {
            style.set_border_style(BorderStyle::Dashed);
            return Ok(());
        }
        "border-dotted" => {
            style.set_border_style(BorderStyle::Dotted);
            return Ok(());
        }
        "border-double" => {
            style.set_border_style(BorderStyle::Double);
            return Ok(());
        }
        "border-hidden" => {
            style.set_border_style(BorderStyle::Hidden);
            return Ok(());
        }
        "border-none" => {
            style.set_border_style(BorderStyle::None);
            return Ok(());
        }
        "border-inherit" => {
            style.set_border_color_keyword(BorderColorKeyword::Inherit);
            return Ok(());
        }
        "border-current" => {
            style.set_border_color_keyword(BorderColorKeyword::Current);
            return Ok(());
        }
        "ring" => {
            style.set_ring_width(1.0);
            return Ok(());
        }
        "divide-y" => {
            style.set_divide_y(1.0);
            return Ok(());
        }
        "divide-x" => {
            style.set_divide_x(1.0);
            return Ok(());
        }
        "divide-x-reverse" => {
            style.set_divide_x_reverse();
            return Ok(());
        }
        "divide-y-reverse" => {
            style.set_divide_y_reverse();
            return Ok(());
        }
        "divide-solid" => {
            style.set_divide_style(BorderStyle::Solid);
            return Ok(());
        }
        "divide-dashed" => {
            style.set_divide_style(BorderStyle::Dashed);
            return Ok(());
        }
        "divide-dotted" => {
            style.set_divide_style(BorderStyle::Dotted);
            return Ok(());
        }
        "divide-double" => {
            style.set_divide_style(BorderStyle::Double);
            return Ok(());
        }
        "divide-none" => {
            style.set_divide_style(BorderStyle::None);
            return Ok(());
        }
        "divide-inherit" => {
            style.set_divide_color_keyword(BorderColorKeyword::Inherit);
            return Ok(());
        }
        "divide-current" => {
            style.set_divide_color_keyword(BorderColorKeyword::Current);
            return Ok(());
        }
        // Section 7: Outline standalone keywords (#102..#104)
        "outline" => {
            style.set_outline_style(OutlineStyle::Solid);
            style.set_outline_width(1.0);
            return Ok(());
        }
        "outline-solid" => {
            style.set_outline_style(OutlineStyle::Solid);
            return Ok(());
        }
        "outline-dashed" => {
            style.set_outline_style(OutlineStyle::Dashed);
            return Ok(());
        }
        "outline-dotted" => {
            style.set_outline_style(OutlineStyle::Dotted);
            return Ok(());
        }
        "outline-double" => {
            style.set_outline_style(OutlineStyle::Double);
            return Ok(());
        }
        "outline-none" => {
            style.set_outline_style(OutlineStyle::None);
            return Ok(());
        }
        "outline-hidden" => {
            style.set_outline_style(OutlineStyle::Hidden);
            return Ok(());
        }
        "outline-inherit" => {
            style.set_outline_color(OutlineColor::Inherit);
            return Ok(());
        }
        "outline-current" => {
            style.set_outline_color(OutlineColor::Current);
            return Ok(());
        }
        // Section 6: Background standalone keywords (#90..#97)
        "bg-fixed" => {
            style.set_bg_attachment(BgAttachment::Fixed);
            return Ok(());
        }
        "bg-local" => {
            style.set_bg_attachment(BgAttachment::Local);
            return Ok(());
        }
        "bg-scroll" => {
            style.set_bg_attachment(BgAttachment::Scroll);
            return Ok(());
        }
        "bg-clip-border" => {
            style.set_bg_clip(BgClip::Border);
            return Ok(());
        }
        "bg-clip-padding" => {
            style.set_bg_clip(BgClip::Padding);
            return Ok(());
        }
        "bg-clip-content" => {
            style.set_bg_clip(BgClip::Content);
            return Ok(());
        }
        "bg-clip-text" => {
            style.set_bg_clip(BgClip::Text);
            return Ok(());
        }
        "bg-origin-border" => {
            style.set_bg_origin(BgOrigin::Border);
            return Ok(());
        }
        "bg-origin-padding" => {
            style.set_bg_origin(BgOrigin::Padding);
            return Ok(());
        }
        "bg-origin-content" => {
            style.set_bg_origin(BgOrigin::Content);
            return Ok(());
        }
        "bg-inherit" => {
            style.set_bg_color_keyword(BgColorKeyword::Inherit);
            return Ok(());
        }
        "bg-current" => {
            style.set_bg_color_keyword(BgColorKeyword::Current);
            return Ok(());
        }
        "bg-none" => {
            style.set_bg_image_none();
            return Ok(());
        }
        "bg-top-left" | "bg-left-top" => {
            style.set_bg_position_preset(BgPositionPreset::TopLeft);
            return Ok(());
        }
        "bg-top" => {
            style.set_bg_position_preset(BgPositionPreset::Top);
            return Ok(());
        }
        "bg-top-right" | "bg-right-top" => {
            style.set_bg_position_preset(BgPositionPreset::TopRight);
            return Ok(());
        }
        "bg-left" => {
            style.set_bg_position_preset(BgPositionPreset::Left);
            return Ok(());
        }
        "bg-center" => {
            style.set_bg_position_preset(BgPositionPreset::Center);
            return Ok(());
        }
        "bg-right" => {
            style.set_bg_position_preset(BgPositionPreset::Right);
            return Ok(());
        }
        "bg-bottom-left" | "bg-left-bottom" => {
            style.set_bg_position_preset(BgPositionPreset::BottomLeft);
            return Ok(());
        }
        "bg-bottom" => {
            style.set_bg_position_preset(BgPositionPreset::Bottom);
            return Ok(());
        }
        "bg-bottom-right" | "bg-right-bottom" => {
            style.set_bg_position_preset(BgPositionPreset::BottomRight);
            return Ok(());
        }
        "bg-repeat" => {
            style.set_bg_repeat(BgRepeat::Repeat);
            return Ok(());
        }
        "bg-no-repeat" => {
            style.set_bg_repeat(BgRepeat::NoRepeat);
            return Ok(());
        }
        "bg-repeat-x" => {
            style.set_bg_repeat(BgRepeat::RepeatX);
            return Ok(());
        }
        "bg-repeat-y" => {
            style.set_bg_repeat(BgRepeat::RepeatY);
            return Ok(());
        }
        "bg-repeat-space" => {
            style.set_bg_repeat(BgRepeat::Space);
            return Ok(());
        }
        "bg-repeat-round" => {
            style.set_bg_repeat(BgRepeat::Round);
            return Ok(());
        }
        "bg-auto" => {
            style.set_bg_size_preset(BgSizePreset::Auto);
            return Ok(());
        }
        "bg-cover" => {
            style.set_bg_size_preset(BgSizePreset::Cover);
            return Ok(());
        }
        "bg-contain" => {
            style.set_bg_size_preset(BgSizePreset::Contain);
            return Ok(());
        }
        "via-none" => {
            style.set_bg_via_none();
            return Ok(());
        }
        "font-thin" => {
            style.set_font_weight(FontWeight::Thin);
            return Ok(());
        }
        "font-extralight" => {
            style.set_font_weight(FontWeight::ExtraLight);
            return Ok(());
        }
        "font-light" => {
            style.set_font_weight(FontWeight::Light);
            return Ok(());
        }
        "font-normal" => {
            style.set_font_weight(FontWeight::Normal);
            return Ok(());
        }
        "font-medium" => {
            style.set_font_weight(FontWeight::Medium);
            return Ok(());
        }
        "font-semibold" => {
            style.set_font_weight(FontWeight::Semibold);
            return Ok(());
        }
        "font-bold" => {
            style.set_font_weight(FontWeight::Bold);
            return Ok(());
        }
        "font-extrabold" => {
            style.set_font_weight(FontWeight::ExtraBold);
            return Ok(());
        }
        "font-black" => {
            style.set_font_weight(FontWeight::Black);
            return Ok(());
        }
        "font-sans" => {
            style.set_font_family(FontFamily::Sans);
            return Ok(());
        }
        "font-serif" => {
            style.set_font_family(FontFamily::Serif);
            return Ok(());
        }
        "font-mono" => {
            style.set_font_family(FontFamily::Mono);
            return Ok(());
        }
        "antialiased" => {
            style.set_font_smoothing(FontSmoothing::Antialiased);
            return Ok(());
        }
        "subpixel-antialiased" => {
            style.set_font_smoothing(FontSmoothing::Subpixel);
            return Ok(());
        }
        "italic" => {
            style.set_font_style(FontStyle::Italic);
            return Ok(());
        }
        "not-italic" => {
            style.set_font_style(FontStyle::Normal);
            return Ok(());
        }
        "normal-nums" => {
            style.set_font_variant_numeric(FontVariantNumeric::NORMAL);
            return Ok(());
        }
        "ordinal" => {
            style.set_font_variant_numeric(FontVariantNumeric::ORDINAL);
            return Ok(());
        }
        "slashed-zero" => {
            style.set_font_variant_numeric(FontVariantNumeric::SLASHED_ZERO);
            return Ok(());
        }
        "lining-nums" => {
            style.set_font_variant_numeric(FontVariantNumeric::LINING_NUMS);
            return Ok(());
        }
        "oldstyle-nums" => {
            style.set_font_variant_numeric(FontVariantNumeric::OLDSTYLE_NUMS);
            return Ok(());
        }
        "proportional-nums" => {
            style.set_font_variant_numeric(FontVariantNumeric::PROPORTIONAL_NUMS);
            return Ok(());
        }
        "tabular-nums" => {
            style.set_font_variant_numeric(FontVariantNumeric::TABULAR_NUMS);
            return Ok(());
        }
        "diagonal-fractions" => {
            style.set_font_variant_numeric(FontVariantNumeric::DIAGONAL_FRACTIONS);
            return Ok(());
        }
        "stacked-fractions" => {
            style.set_font_variant_numeric(FontVariantNumeric::STACKED_FRACTIONS);
            return Ok(());
        }
        "line-clamp-none" => {
            style.set_line_clamp(LineClamp::None);
            return Ok(());
        }
        "list-none" => {
            style.set_list_style_type(ListStyleType::None);
            return Ok(());
        }
        "list-disc" => {
            style.set_list_style_type(ListStyleType::Disc);
            return Ok(());
        }
        "list-decimal" => {
            style.set_list_style_type(ListStyleType::Decimal);
            return Ok(());
        }
        "list-inside" => {
            style.set_list_style_position(ListStylePosition::Inside);
            return Ok(());
        }
        "list-outside" => {
            style.set_list_style_position(ListStylePosition::Outside);
            return Ok(());
        }
        "list-image-none" => {
            style.set_list_style_image(ListStyleImage::None);
            return Ok(());
        }
        "text-left" => {
            style.set_text_align(TextAlign::Left);
            return Ok(());
        }
        "text-center" => {
            style.set_text_align(TextAlign::Center);
            return Ok(());
        }
        "text-right" => {
            style.set_text_align(TextAlign::Right);
            return Ok(());
        }
        "text-justify" => {
            style.set_text_align(TextAlign::Justify);
            return Ok(());
        }
        "text-start" => {
            style.set_text_align(TextAlign::Start);
            return Ok(());
        }
        "text-end" => {
            style.set_text_align(TextAlign::End);
            return Ok(());
        }
        "text-inherit" => {
            style.set_text_color_keyword(TextColorKeyword::Inherit);
            return Ok(());
        }
        "text-current" => {
            style.set_text_color_keyword(TextColorKeyword::Current);
            return Ok(());
        }
        "text-ellipsis" => {
            style.set_text_overflow(TextOverflow::Ellipsis);
            return Ok(());
        }
        "text-clip" => {
            style.set_text_overflow(TextOverflow::Clip);
            return Ok(());
        }
        "text-wrap" => {
            style.set_text_wrap(TextWrap::Wrap);
            return Ok(());
        }
        "text-nowrap" => {
            style.set_text_wrap(TextWrap::Nowrap);
            return Ok(());
        }
        "text-balance" => {
            style.set_text_wrap(TextWrap::Balance);
            return Ok(());
        }
        "text-pretty" => {
            style.set_text_wrap(TextWrap::Pretty);
            return Ok(());
        }
        "underline" => {
            style.set_decoration_line(TextDecorationLine::UNDERLINE);
            return Ok(());
        }
        "overline" => {
            style.set_decoration_line(TextDecorationLine::OVERLINE);
            return Ok(());
        }
        "line-through" => {
            style.set_decoration_line(TextDecorationLine::LINE_THROUGH);
            return Ok(());
        }
        "no-underline" => {
            style.set_decoration_line(TextDecorationLine::NONE);
            return Ok(());
        }
        "decoration-solid" => {
            style.set_decoration_style(TextDecorationStyle::Solid);
            return Ok(());
        }
        "decoration-double" => {
            style.set_decoration_style(TextDecorationStyle::Double);
            return Ok(());
        }
        "decoration-dotted" => {
            style.set_decoration_style(TextDecorationStyle::Dotted);
            return Ok(());
        }
        "decoration-dashed" => {
            style.set_decoration_style(TextDecorationStyle::Dashed);
            return Ok(());
        }
        "decoration-wavy" => {
            style.set_decoration_style(TextDecorationStyle::Wavy);
            return Ok(());
        }
        "decoration-auto" => {
            style.set_decoration_thickness(TextDecorationThickness::Auto);
            return Ok(());
        }
        "decoration-from-font" => {
            style.set_decoration_thickness(TextDecorationThickness::FromFont);
            return Ok(());
        }
        "decoration-inherit" => {
            style.set_decoration_color(DecorationColor::Inherit);
            return Ok(());
        }
        "decoration-current" => {
            style.set_decoration_color(DecorationColor::Current);
            return Ok(());
        }
        "underline-offset-auto" => {
            style.set_underline_offset(TextUnderlineOffset::Auto);
            return Ok(());
        }
        "uppercase" => {
            style.set_text_transform(TextTransform::Uppercase);
            return Ok(());
        }
        "lowercase" => {
            style.set_text_transform(TextTransform::Lowercase);
            return Ok(());
        }
        "capitalize" => {
            style.set_text_transform(TextTransform::Capitalize);
            return Ok(());
        }
        "normal-case" => {
            style.set_text_transform(TextTransform::None);
            return Ok(());
        }
        "align-baseline" => {
            style.set_vertical_align(VerticalAlign::Baseline);
            return Ok(());
        }
        "align-top" => {
            style.set_vertical_align(VerticalAlign::Top);
            return Ok(());
        }
        "align-middle" => {
            style.set_vertical_align(VerticalAlign::Middle);
            return Ok(());
        }
        "align-bottom" => {
            style.set_vertical_align(VerticalAlign::Bottom);
            return Ok(());
        }
        "align-text-top" => {
            style.set_vertical_align(VerticalAlign::TextTop);
            return Ok(());
        }
        "align-text-bottom" => {
            style.set_vertical_align(VerticalAlign::TextBottom);
            return Ok(());
        }
        "align-sub" => {
            style.set_vertical_align(VerticalAlign::Sub);
            return Ok(());
        }
        "align-super" => {
            style.set_vertical_align(VerticalAlign::Super);
            return Ok(());
        }
        "whitespace-normal" => {
            style.set_white_space(WhiteSpace::Normal);
            return Ok(());
        }
        "whitespace-nowrap" => {
            style.set_white_space(WhiteSpace::Nowrap);
            return Ok(());
        }
        "whitespace-pre" => {
            style.set_white_space(WhiteSpace::Pre);
            return Ok(());
        }
        "whitespace-pre-line" => {
            style.set_white_space(WhiteSpace::PreLine);
            return Ok(());
        }
        "whitespace-pre-wrap" => {
            style.set_white_space(WhiteSpace::PreWrap);
            return Ok(());
        }
        "whitespace-break-spaces" => {
            style.set_white_space(WhiteSpace::BreakSpaces);
            return Ok(());
        }
        "truncate" | "text-truncate" => {
            style.set_truncate();
            return Ok(());
        }
        "break-normal" => {
            style.set_word_break(WordBreak::Normal);
            return Ok(());
        }
        "break-all" => {
            style.set_word_break(WordBreak::All);
            return Ok(());
        }
        "break-keep" => {
            style.set_word_break(WordBreak::Keep);
            return Ok(());
        }
        "wrap-normal" => {
            style.set_overflow_wrap(OverflowWrap::Normal);
            return Ok(());
        }
        "wrap-break-word" | "break-words" => {
            style.set_overflow_wrap(OverflowWrap::BreakWord);
            return Ok(());
        }
        "wrap-anywhere" => {
            style.set_overflow_wrap(OverflowWrap::Anywhere);
            return Ok(());
        }
        "hyphens-none" => {
            style.set_hyphens(Hyphens::None);
            return Ok(());
        }
        "hyphens-manual" => {
            style.set_hyphens(Hyphens::Manual);
            return Ok(());
        }
        "hyphens-auto" => {
            style.set_hyphens(Hyphens::Auto);
            return Ok(());
        }
        "content-none" => {
            style.set_content_value(ContentValue::None);
            return Ok(());
        }
        "box-decoration-clone" => {
            style.set_box_decoration_break(BoxDecorationBreak::Clone);
            return Ok(());
        }
        "box-decoration-slice" => {
            style.set_box_decoration_break(BoxDecorationBreak::Slice);
            return Ok(());
        }
        "break-after-auto" => {
            style.set_break_after(BreakEdge::Auto);
            return Ok(());
        }
        "break-after-avoid" => {
            style.set_break_after(BreakEdge::Avoid);
            return Ok(());
        }
        "break-after-all" => {
            style.set_break_after(BreakEdge::All);
            return Ok(());
        }
        "break-after-avoid-page" => {
            style.set_break_after(BreakEdge::AvoidPage);
            return Ok(());
        }
        "break-after-page" => {
            style.set_break_after(BreakEdge::Page);
            return Ok(());
        }
        "break-after-left" => {
            style.set_break_after(BreakEdge::Left);
            return Ok(());
        }
        "break-after-right" => {
            style.set_break_after(BreakEdge::Right);
            return Ok(());
        }
        "break-after-column" => {
            style.set_break_after(BreakEdge::Column);
            return Ok(());
        }
        "break-before-auto" => {
            style.set_break_before(BreakEdge::Auto);
            return Ok(());
        }
        "break-before-avoid" => {
            style.set_break_before(BreakEdge::Avoid);
            return Ok(());
        }
        "break-before-all" => {
            style.set_break_before(BreakEdge::All);
            return Ok(());
        }
        "break-before-avoid-page" => {
            style.set_break_before(BreakEdge::AvoidPage);
            return Ok(());
        }
        "break-before-page" => {
            style.set_break_before(BreakEdge::Page);
            return Ok(());
        }
        "break-before-left" => {
            style.set_break_before(BreakEdge::Left);
            return Ok(());
        }
        "break-before-right" => {
            style.set_break_before(BreakEdge::Right);
            return Ok(());
        }
        "break-before-column" => {
            style.set_break_before(BreakEdge::Column);
            return Ok(());
        }
        "break-inside-auto" => {
            style.set_break_inside(BreakInside::Auto);
            return Ok(());
        }
        "break-inside-avoid" => {
            style.set_break_inside(BreakInside::Avoid);
            return Ok(());
        }
        "break-inside-avoid-page" => {
            style.set_break_inside(BreakInside::AvoidPage);
            return Ok(());
        }
        "break-inside-avoid-column" => {
            style.set_break_inside(BreakInside::AvoidColumn);
            return Ok(());
        }
        // Section 8: Effects standalone keywords (#106..#119)
        "ring-inset" => {
            style.set_ring_inset();
            return Ok(());
        }
        "ring-inherit" => {
            style.set_ring_color_keyword(BorderColorKeyword::Inherit);
            return Ok(());
        }
        "ring-current" => {
            style.set_ring_color_keyword(BorderColorKeyword::Current);
            return Ok(());
        }
        "inset-ring" => {
            style.set_inset_ring_width(1.0);
            return Ok(());
        }
        "mix-blend-normal" => { style.set_mix_blend_mode(MixBlendMode::Normal); return Ok(()); }
        "mix-blend-multiply" => { style.set_mix_blend_mode(MixBlendMode::Multiply); return Ok(()); }
        "mix-blend-screen" => { style.set_mix_blend_mode(MixBlendMode::Screen); return Ok(()); }
        "mix-blend-overlay" => { style.set_mix_blend_mode(MixBlendMode::Overlay); return Ok(()); }
        "mix-blend-darken" => { style.set_mix_blend_mode(MixBlendMode::Darken); return Ok(()); }
        "mix-blend-lighten" => { style.set_mix_blend_mode(MixBlendMode::Lighten); return Ok(()); }
        "mix-blend-color-dodge" => { style.set_mix_blend_mode(MixBlendMode::ColorDodge); return Ok(()); }
        "mix-blend-color-burn" => { style.set_mix_blend_mode(MixBlendMode::ColorBurn); return Ok(()); }
        "mix-blend-hard-light" => { style.set_mix_blend_mode(MixBlendMode::HardLight); return Ok(()); }
        "mix-blend-soft-light" => { style.set_mix_blend_mode(MixBlendMode::SoftLight); return Ok(()); }
        "mix-blend-difference" => { style.set_mix_blend_mode(MixBlendMode::Difference); return Ok(()); }
        "mix-blend-exclusion" => { style.set_mix_blend_mode(MixBlendMode::Exclusion); return Ok(()); }
        "mix-blend-hue" => { style.set_mix_blend_mode(MixBlendMode::Hue); return Ok(()); }
        "mix-blend-saturation" => { style.set_mix_blend_mode(MixBlendMode::Saturation); return Ok(()); }
        "mix-blend-color" => { style.set_mix_blend_mode(MixBlendMode::Color); return Ok(()); }
        "mix-blend-luminosity" => { style.set_mix_blend_mode(MixBlendMode::Luminosity); return Ok(()); }
        "mix-blend-plus-darker" => { style.set_mix_blend_mode(MixBlendMode::PlusDarker); return Ok(()); }
        "mix-blend-plus-lighter" => { style.set_mix_blend_mode(MixBlendMode::PlusLighter); return Ok(()); }
        "bg-blend-normal" => { style.set_bg_blend_mode(BgBlendMode::Normal); return Ok(()); }
        "bg-blend-multiply" => { style.set_bg_blend_mode(BgBlendMode::Multiply); return Ok(()); }
        "bg-blend-screen" => { style.set_bg_blend_mode(BgBlendMode::Screen); return Ok(()); }
        "bg-blend-overlay" => { style.set_bg_blend_mode(BgBlendMode::Overlay); return Ok(()); }
        "bg-blend-darken" => { style.set_bg_blend_mode(BgBlendMode::Darken); return Ok(()); }
        "bg-blend-lighten" => { style.set_bg_blend_mode(BgBlendMode::Lighten); return Ok(()); }
        "bg-blend-color-dodge" => { style.set_bg_blend_mode(BgBlendMode::ColorDodge); return Ok(()); }
        "bg-blend-color-burn" => { style.set_bg_blend_mode(BgBlendMode::ColorBurn); return Ok(()); }
        "bg-blend-hard-light" => { style.set_bg_blend_mode(BgBlendMode::HardLight); return Ok(()); }
        "bg-blend-soft-light" => { style.set_bg_blend_mode(BgBlendMode::SoftLight); return Ok(()); }
        "bg-blend-difference" => { style.set_bg_blend_mode(BgBlendMode::Difference); return Ok(()); }
        "bg-blend-exclusion" => { style.set_bg_blend_mode(BgBlendMode::Exclusion); return Ok(()); }
        "bg-blend-hue" => { style.set_bg_blend_mode(BgBlendMode::Hue); return Ok(()); }
        "bg-blend-saturation" => { style.set_bg_blend_mode(BgBlendMode::Saturation); return Ok(()); }
        "bg-blend-color" => { style.set_bg_blend_mode(BgBlendMode::Color); return Ok(()); }
        "bg-blend-luminosity" => { style.set_bg_blend_mode(BgBlendMode::Luminosity); return Ok(()); }
        "mask-clip-border" => { style.set_mask_clip(MaskClip::Border); return Ok(()); }
        "mask-clip-padding" => { style.set_mask_clip(MaskClip::Padding); return Ok(()); }
        "mask-clip-content" => { style.set_mask_clip(MaskClip::Content); return Ok(()); }
        "mask-clip-fill" => { style.set_mask_clip(MaskClip::Fill); return Ok(()); }
        "mask-clip-stroke" => { style.set_mask_clip(MaskClip::Stroke); return Ok(()); }
        "mask-clip-view" => { style.set_mask_clip(MaskClip::View); return Ok(()); }
        "mask-no-clip" => { style.set_mask_clip(MaskClip::NoClip); return Ok(()); }
        "mask-add" => { style.set_mask_composite(MaskComposite::Add); return Ok(()); }
        "mask-subtract" => { style.set_mask_composite(MaskComposite::Subtract); return Ok(()); }
        "mask-intersect" => { style.set_mask_composite(MaskComposite::Intersect); return Ok(()); }
        "mask-exclude" => { style.set_mask_composite(MaskComposite::Exclude); return Ok(()); }
        "mask-alpha" => { style.set_mask_mode(MaskMode::Alpha); return Ok(()); }
        "mask-luminance" => { style.set_mask_mode(MaskMode::Luminance); return Ok(()); }
        "mask-match" => { style.set_mask_mode(MaskMode::MatchSource); return Ok(()); }
        "mask-origin-border" => { style.set_mask_origin(MaskOrigin::Border); return Ok(()); }
        "mask-origin-padding" => { style.set_mask_origin(MaskOrigin::Padding); return Ok(()); }
        "mask-origin-content" => { style.set_mask_origin(MaskOrigin::Content); return Ok(()); }
        "mask-origin-fill" => { style.set_mask_origin(MaskOrigin::Fill); return Ok(()); }
        "mask-origin-stroke" => { style.set_mask_origin(MaskOrigin::Stroke); return Ok(()); }
        "mask-origin-view" => { style.set_mask_origin(MaskOrigin::View); return Ok(()); }
        "mask-top-left" | "mask-left-top" => { style.set_mask_pos_preset(BgPositionPreset::TopLeft); return Ok(()); }
        "mask-top" => { style.set_mask_pos_preset(BgPositionPreset::Top); return Ok(()); }
        "mask-top-right" | "mask-right-top" => { style.set_mask_pos_preset(BgPositionPreset::TopRight); return Ok(()); }
        "mask-left" => { style.set_mask_pos_preset(BgPositionPreset::Left); return Ok(()); }
        "mask-center" => { style.set_mask_pos_preset(BgPositionPreset::Center); return Ok(()); }
        "mask-right" => { style.set_mask_pos_preset(BgPositionPreset::Right); return Ok(()); }
        "mask-bottom-left" | "mask-left-bottom" => { style.set_mask_pos_preset(BgPositionPreset::BottomLeft); return Ok(()); }
        "mask-bottom" => { style.set_mask_pos_preset(BgPositionPreset::Bottom); return Ok(()); }
        "mask-bottom-right" | "mask-right-bottom" => { style.set_mask_pos_preset(BgPositionPreset::BottomRight); return Ok(()); }
        "mask-repeat" => { style.set_mask_repeat(MaskRepeat::Repeat); return Ok(()); }
        "mask-no-repeat" => { style.set_mask_repeat(MaskRepeat::NoRepeat); return Ok(()); }
        "mask-repeat-x" => { style.set_mask_repeat(MaskRepeat::RepeatX); return Ok(()); }
        "mask-repeat-y" => { style.set_mask_repeat(MaskRepeat::RepeatY); return Ok(()); }
        "mask-repeat-space" => { style.set_mask_repeat(MaskRepeat::Space); return Ok(()); }
        "mask-repeat-round" => { style.set_mask_repeat(MaskRepeat::Round); return Ok(()); }
        "mask-auto" => { style.set_mask_size_preset(BgSizePreset::Auto); return Ok(()); }
        "mask-cover" => { style.set_mask_size_preset(BgSizePreset::Cover); return Ok(()); }
        "mask-contain" => { style.set_mask_size_preset(BgSizePreset::Contain); return Ok(()); }
        "mask-type-alpha" => { style.set_mask_type(MaskType::Alpha); return Ok(()); }
        "mask-type-luminance" => { style.set_mask_type(MaskType::Luminance); return Ok(()); }
        "mask-none" => { style.set_mask_none(); return Ok(()); }
        "mask-linear" => { style.set_mask_linear_angle(0.0); return Ok(()); }
        "mask-radial" => { style.set_mask_radial(); return Ok(()); }
        "mask-conic" => { style.set_mask_conic_angle(0.0); return Ok(()); }
        "mask-circle" | "mask-radial-circle" => { style.set_mask_radial_shape(RadialShape::Circle); return Ok(()); }
        "mask-ellipse" | "mask-radial-ellipse" => { style.set_mask_radial_shape(RadialShape::Ellipse); return Ok(()); }
        "mask-radial-closest-side" => { style.set_mask_radial_extent(RadialExtent::ClosestSide); return Ok(()); }
        "mask-radial-farthest-side" => { style.set_mask_radial_extent(RadialExtent::FarthestSide); return Ok(()); }
        "mask-radial-closest-corner" => { style.set_mask_radial_extent(RadialExtent::ClosestCorner); return Ok(()); }
        "mask-radial-farthest-corner" => { style.set_mask_radial_extent(RadialExtent::FarthestCorner); return Ok(()); }
        "mask-radial-at-top-left" | "mask-radial-at-left-top" => {
            style.set_mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(0.0));
            return Ok(());
        }
        "mask-radial-at-top" => {
            style.set_mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(0.0));
            return Ok(());
        }
        "mask-radial-at-top-right" | "mask-radial-at-right-top" => {
            style.set_mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(0.0));
            return Ok(());
        }
        "mask-radial-at-left" => {
            style.set_mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(50.0));
            return Ok(());
        }
        "mask-radial-at-center" => {
            style.set_mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(50.0));
            return Ok(());
        }
        "mask-radial-at-right" => {
            style.set_mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(50.0));
            return Ok(());
        }
        "mask-radial-at-bottom-left" | "mask-radial-at-left-bottom" => {
            style.set_mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(100.0));
            return Ok(());
        }
        "mask-radial-at-bottom" => {
            style.set_mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(100.0));
            return Ok(());
        }
        "mask-radial-at-bottom-right" | "mask-radial-at-right-bottom" => {
            style.set_mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(100.0));
            return Ok(());
        }
        _ => {}
    }

    // Aspect ratio: aspect-square, aspect-video, aspect-auto, aspect-<w>/<h>, aspect-[<value>]
    if let Some(rest) = token.strip_prefix("aspect-") {
        let ar = parse_aspect_ratio(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_aspect_ratio(ar);
        return Ok(());
    }

    // Multi-column layout: columns-<N>, columns-3xs..7xl, columns-auto, columns-[<value>]
    if let Some(rest) = token.strip_prefix("columns-") {
        let cols = parse_columns(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_columns(cols);
        return Ok(());
    }

    // Per-corner & uniform border radius: rounded, rounded-*, rounded-t/r/b/l/tl/tr/br/bl(-*)
    if token == "rounded" || token.starts_with("rounded-") {
        if let Some(corners) = parse_rounded_token(token) {
            style.set_border_radius_corners(corners);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Flex basis: basis-0..96, basis-px, basis-auto, basis-full, basis-<n>/<d>, basis-3xs..7xl, basis-[<len>]
    if let Some(rest) = token.strip_prefix("basis-") {
        let len = parse_flex_basis(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_flex_basis(len);
        return Ok(());
    }

    // Flex shorthand: flex-<n>, flex-<n>/<d>, flex-[<value>]
    if let Some(rest) = token.strip_prefix("flex-") {
        let (g, s, b) = parse_flex_shorthand(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_flex_shorthand(g, s, b);
        return Ok(());
    }

    // Flex grow: grow-0, grow-<n>, grow-[<n>]
    if let Some(rest) = token.strip_prefix("grow-") {
        let g = parse_nonneg_number_or_arbitrary(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_flex_grow(g);
        return Ok(());
    }

    // Flex shrink: shrink-0, shrink-<n>, shrink-[<n>]
    if let Some(rest) = token.strip_prefix("shrink-") {
        let s = parse_nonneg_number_or_arbitrary(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_flex_shrink(s);
        return Ok(());
    }

    // Grid template columns & rows: grid-cols-1..12, grid-cols-none, grid-cols-subgrid, grid-cols-[<tracks>]
    if let Some(rest) = token.strip_prefix("grid-cols-") {
        let tpl = parse_grid_template(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_template_columns(tpl);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("grid-rows-") {
        let tpl = parse_grid_template(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_template_rows(tpl);
        return Ok(());
    }

    // Grid auto columns & auto rows arbitrary tracks: auto-cols-[<track>], auto-rows-[<track>]
    if let Some(rest) = token.strip_prefix("auto-cols-") {
        let inner = rest
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let track = parse_grid_track(inner).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_auto_columns(track);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("auto-rows-") {
        let inner = rest
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        let track = parse_grid_track(inner).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_auto_rows(track);
        return Ok(());
    }

    // Grid column & row spans and arbitrary placement: col-span-*, row-span-*, col-[...], row-[...]
    if let Some(rest) = token.strip_prefix("col-span-") {
        let n = parse_positive_u16_or_arbitrary(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_col(Some(GridLine::Span(n)), Some(GridLine::Span(n)));
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("row-span-") {
        let n = parse_positive_u16_or_arbitrary(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_row(Some(GridLine::Span(n)), Some(GridLine::Span(n)));
        return Ok(());
    }
    if let Some(inner) = token.strip_prefix("col-[").and_then(|s| s.strip_suffix(']')) {
        let (s, e) =
            parse_grid_line_pair(inner).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_col(s, e);
        return Ok(());
    }
    if let Some(inner) = token.strip_prefix("row-[").and_then(|s| s.strip_suffix(']')) {
        let (s, e) =
            parse_grid_line_pair(inner).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_row(s, e);
        return Ok(());
    }

    // Signed order, grid line start/end, positioning offsets & z-index
    // Supports optional leading `-` (`-order-1`, `-col-start-1`, `-top-1`, `-z-10`).
    let (neg_offset, pos_tok) = match token.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, token),
    };
    if let Some(rest) = pos_tok.strip_prefix("order-") {
        let ord = parse_order(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_order(ord);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("col-start-") {
        let line = parse_signed_grid_line(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_col(Some(line), None);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("col-end-") {
        let line = parse_signed_grid_line(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_col(None, Some(line));
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("row-start-") {
        let line = parse_signed_grid_line(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_row(Some(line), None);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("row-end-") {
        let line = parse_signed_grid_line(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_row(None, Some(line));
        return Ok(());
    }
    // Section 8 prefix-order-sensitive utilities BEFORE positioning `inset-*`:
    if !neg_offset {
        if let Some(rest) = token.strip_prefix("inset-shadow-") {
            apply_inset_shadow_rest(style, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("inset-ring-") {
            apply_inset_ring_rest(style, rest, raw_token)?;
            return Ok(());
        }
    }

    // Signed/unsigned mask-linear-* and mask-conic-*:
    if let Some(rest) = pos_tok.strip_prefix("mask-linear-from-") {
        if neg_offset {
            return Err(ParseError::unknown(raw_token));
        }
        apply_mask_stop(style, 1 << 4, false, rest, raw_token)?;
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("mask-linear-to-") {
        if neg_offset {
            return Err(ParseError::unknown(raw_token));
        }
        apply_mask_stop(style, 1 << 4, true, rest, raw_token)?;
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("mask-linear-") {
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let decoded = decode_tailwind_arbitrary_str(inner);
            let trimmed = decoded.trim();
            if let Some(deg) = parse_css_angle_deg(trimmed) {
                style.set_mask_linear_angle(if neg_offset { -deg } else { deg });
                return Ok(());
            }
            if !neg_offset && trimmed.contains(',') {
                let css_grad = format!("linear-gradient({trimmed})");
                style.set_text_str(TextStrSlot::MaskImageCustom, &css_grad);
                return Ok(());
            }
            return Err(ParseError::unknown(raw_token));
        }
        let deg = parse_nonneg_decimal_token(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_mask_linear_angle(if neg_offset { -deg } else { deg });
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("mask-conic-from-") {
        if neg_offset {
            return Err(ParseError::unknown(raw_token));
        }
        apply_mask_stop(style, 1 << 6, false, rest, raw_token)?;
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("mask-conic-to-") {
        if neg_offset {
            return Err(ParseError::unknown(raw_token));
        }
        apply_mask_stop(style, 1 << 6, true, rest, raw_token)?;
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("mask-conic-") {
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let decoded = decode_tailwind_arbitrary_str(inner);
            let trimmed = decoded.trim();
            if let Some(deg) = parse_css_angle_deg(trimmed) {
                style.set_mask_conic_angle(if neg_offset { -deg } else { deg });
                return Ok(());
            }
            if !neg_offset && trimmed.contains(',') {
                let css_grad = format!("conic-gradient({trimmed})");
                style.set_text_str(TextStrSlot::MaskImageCustom, &css_grad);
                return Ok(());
            }
            return Err(ParseError::unknown(raw_token));
        }
        let deg = parse_nonneg_decimal_token(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_mask_conic_angle(if neg_offset { -deg } else { deg });
        return Ok(());
    }

    // Unsigned mask-* utilities (#111..#119)
    if !neg_offset && token.starts_with("mask-") {
        if let Some(inner) = token
            .strip_prefix("mask-position-[")
            .and_then(|s| s.strip_suffix(']'))
        {
            let (x, y) = parse_bg_position_arbitrary(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            style.set_mask_pos_coords(x, y);
            return Ok(());
        }
        if let Some(inner) = token
            .strip_prefix("mask-size-[")
            .and_then(|s| s.strip_suffix(']'))
        {
            let (w, h) = parse_bg_size_arbitrary(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            style.set_mask_size_custom(w, h);
            return Ok(());
        }
        if let Some(inner) = token
            .strip_prefix("mask-radial-at-[")
            .and_then(|s| s.strip_suffix(']'))
        {
            let (x, y) = parse_bg_position_arbitrary(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            style.set_mask_radial_at(x, y);
            return Ok(());
        }
        if let Some(inner) = token
            .strip_prefix("mask-radial-[")
            .and_then(|s| s.strip_suffix(']'))
        {
            let decoded = decode_tailwind_arbitrary_str(inner);
            let trimmed = decoded.trim();
            if trimmed.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            if let Some((shape, extent, at)) = parse_radial_arbitrary(inner) {
                style.set_mask_radial();
                if let Some(sh) = shape {
                    style.set_mask_radial_shape(sh);
                }
                if let Some(ex) = extent {
                    style.set_mask_radial_extent(ex);
                }
                if let Some((ax, ay)) = at {
                    style.set_mask_radial_at(ax, ay);
                }
                return Ok(());
            }
            if trimmed.contains(',') {
                let css_grad = format!("radial-gradient({trimmed})");
                style.set_text_str(TextStrSlot::MaskImageCustom, &css_grad);
                return Ok(());
            }
            if let Some((w, h)) = parse_bg_size_arbitrary(inner) {
                style.set_mask_radial();
                style.set_mask_size_custom(w, h);
                return Ok(());
            }
            return Err(ParseError::unknown(raw_token));
        }
        if let Some(rest) = token.strip_prefix("mask-t-from-") {
            apply_mask_stop(style, 1 << 0, false, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("mask-t-to-") {
            apply_mask_stop(style, 1 << 0, true, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("mask-r-from-") {
            apply_mask_stop(style, 1 << 1, false, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("mask-r-to-") {
            apply_mask_stop(style, 1 << 1, true, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("mask-b-from-") {
            apply_mask_stop(style, 1 << 2, false, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("mask-b-to-") {
            apply_mask_stop(style, 1 << 2, true, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("mask-l-from-") {
            apply_mask_stop(style, 1 << 3, false, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("mask-l-to-") {
            apply_mask_stop(style, 1 << 3, true, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("mask-x-from-") {
            apply_mask_stop(style, (1 << 1) | (1 << 3), false, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("mask-x-to-") {
            apply_mask_stop(style, (1 << 1) | (1 << 3), true, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("mask-y-from-") {
            apply_mask_stop(style, (1 << 0) | (1 << 2), false, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("mask-y-to-") {
            apply_mask_stop(style, (1 << 0) | (1 << 2), true, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("mask-radial-from-") {
            apply_mask_stop(style, 1 << 5, false, rest, raw_token)?;
            return Ok(());
        }
        if let Some(rest) = token.strip_prefix("mask-radial-to-") {
            apply_mask_stop(style, 1 << 5, true, rest, raw_token)?;
            return Ok(());
        }
        if let Some(inner) = token
            .strip_prefix("mask-[")
            .and_then(|s| s.strip_suffix(']'))
        {
            if inner.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            if let Some(len_inner) = inner.strip_prefix("length:") {
                let (w, h) = parse_bg_size_arbitrary(len_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_mask_size_custom(w, h);
                return Ok(());
            }
            if let Some(pos_inner) = inner.strip_prefix("position:") {
                let (x, y) = parse_bg_position_arbitrary(pos_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_mask_pos_coords(x, y);
                return Ok(());
            }
            let decoded = decode_tailwind_arbitrary_str(inner);
            style.set_text_str(TextStrSlot::MaskImageCustom, &decoded);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }

    if let Some(rest) = pos_tok.strip_prefix("inset-x-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(None, Some(v), None, Some(v));
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("inset-y-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(Some(v), None, Some(v), None);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("inset-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(Some(v), Some(v), Some(v), Some(v));
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("top-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(Some(v), None, None, None);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("right-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(None, Some(v), None, None);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("bottom-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(None, None, Some(v), None);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("left-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(None, None, None, Some(v));
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("start-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(None, None, None, Some(v));
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("end-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(None, Some(v), None, None);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("z-") {
        let z = parse_z_index(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_z_index(z);
        return Ok(());
    }

    // Signed tracking, underline-offset, indent, space-x/y, negative margins:
    if let Some(rest) = pos_tok.strip_prefix("tracking-") {
        let ls = parse_letter_spacing(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_letter_spacing(ls);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("underline-offset-") {
        let uo = parse_underline_offset(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_underline_offset(uo);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("indent-") {
        let px = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_text_indent(px);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("space-x-") {
        let px = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_space_x(px);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("space-y-") {
        let px = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_space_y(px);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("outline-offset-") {
        let px = parse_outline_offset(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_outline_offset(px);
        return Ok(());
    }

    // Signed/unsigned gradients: bg-linear-*, -bg-linear-*, bg-gradient-to-*, bg-radial*, bg-conic*, -bg-conic-*
    if let Some(rest) = pos_tok
        .strip_prefix("bg-linear-")
        .or_else(|| (!neg_offset).then(|| token.strip_prefix("bg-gradient-")).flatten())
    {
        let (core, interp) = split_gradient_interp(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        if !neg_offset {
            if let Some(dir) = parse_bg_linear_dir(core) {
                style.set_bg_linear_dir(dir);
                if let Some(i) = interp {
                    style.set_bg_interp(i);
                }
                return Ok(());
            }
        }
        if let Some(inner) = core.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let decoded = decode_tailwind_arbitrary_str(inner);
            let trimmed = decoded.trim();
            if !neg_offset {
                if let Some(dir) = parse_css_linear_dir_phrase(trimmed) {
                    style.set_bg_linear_dir(dir);
                    if let Some(i) = interp {
                        style.set_bg_interp(i);
                    }
                    return Ok(());
                }
            }
            if let Some(deg) = parse_css_angle_deg(trimmed) {
                style.set_bg_linear_angle(if neg_offset { -deg } else { deg });
                if let Some(i) = interp {
                    style.set_bg_interp(i);
                }
                return Ok(());
            }
            return Err(ParseError::unknown(raw_token));
        }
        if let Some(deg) = parse_nonneg_decimal_token(core) {
            style.set_bg_linear_angle(if neg_offset { -deg } else { deg });
            if let Some(i) = interp {
                style.set_bg_interp(i);
            }
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if !neg_offset && (token == "bg-radial" || token.starts_with("bg-radial/") || token.starts_with("bg-radial-")) {
        let rest = token.strip_prefix("bg-radial").unwrap_or("");
        let (core, interp) = split_gradient_interp(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        if core.is_empty() {
            style.set_bg_radial();
            if let Some(i) = interp {
                style.set_bg_interp(i);
            }
            return Ok(());
        }
        if let Some(inner) = core.strip_prefix("-[").and_then(|s| s.strip_suffix(']')) {
            let (shape, extent, at) = parse_radial_arbitrary(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            style.set_bg_radial();
            if let Some(sh) = shape {
                style.set_bg_radial_shape(sh);
            }
            if let Some(ex) = extent {
                style.set_bg_radial_extent(ex);
            }
            if let Some((ax, ay)) = at {
                style.set_bg_grad_at(ax, ay);
            }
            if let Some(i) = interp {
                style.set_bg_interp(i);
            }
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if pos_tok == "bg-conic" || pos_tok.starts_with("bg-conic/") || pos_tok.starts_with("bg-conic-") {
        let rest = pos_tok.strip_prefix("bg-conic").unwrap_or("");
        let (core, interp) = split_gradient_interp(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        if core.is_empty() && !neg_offset {
            style.set_bg_conic(0.0);
            if let Some(i) = interp {
                style.set_bg_interp(i);
            }
            return Ok(());
        }
        if let Some(inner) = core.strip_prefix("-[").and_then(|s| s.strip_suffix(']')) {
            let (deg, at) = parse_conic_arbitrary(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            style.set_bg_conic(if neg_offset { -deg } else { deg });
            if let Some((ax, ay)) = at {
                style.set_bg_grad_at(ax, ay);
            }
            if let Some(i) = interp {
                style.set_bg_interp(i);
            }
            return Ok(());
        }
        if let Some(deg_str) = core.strip_prefix('-') {
            if let Some(deg) = parse_nonneg_decimal_token(deg_str) {
                style.set_bg_conic(if neg_offset { -deg } else { deg });
                if let Some(i) = interp {
                    style.set_bg_interp(i);
                }
                return Ok(());
            }
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Padding: p-*, px-*, py-*, pt-*, pr-*, pb-*, pl-*, ps-*, pe-*
    if let Some(rest) = token.strip_prefix("p-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(Some(v), Some(v), Some(v), Some(v));
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("px-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(None, Some(v), None, Some(v));
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("py-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(Some(v), None, Some(v), None);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("pt-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(Some(v), None, None, None);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("pr-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(None, Some(v), None, None);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("pb-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(None, None, Some(v), None);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("pl-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(None, None, None, Some(v));
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("ps-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(None, None, None, Some(v));
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("pe-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(None, Some(v), None, None);
        return Ok(());
    }

    // Margin (positive & negative, physical & logical):
    // m-*, mx-*, my-*, mt-*, mr-*, mb-*, ml-*, ms-*, me-*
    if let Some(rest) = pos_tok.strip_prefix("m-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(Some(v), Some(v), Some(v), Some(v), true);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("mx-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, Some(v), None, Some(v), true);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("my-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(Some(v), None, Some(v), None, false);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("mt-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(Some(v), None, None, None, false);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("mr-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, Some(v), None, None, true);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("mb-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, None, Some(v), None, false);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("ml-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, None, None, Some(v), true);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("ms-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, None, None, Some(v), true);
        return Ok(());
    }
    if let Some(rest) = pos_tok.strip_prefix("me-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, Some(v), None, None, true);
        return Ok(());
    }

    // Gap: gap-x-*, gap-y-*, gap-*
    if let Some(rest) = token.strip_prefix("gap-x-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_gap(Some(v), None);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("gap-y-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_gap(None, Some(v));
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("gap-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_gap(Some(v), Some(v));
        return Ok(());
    }

    // Sizing (physical + logical):
    // min-w-*, max-w-*, min-h-*, max-h-*, w-*, h-*, size-*,
    // min-inline-*, max-inline-*, inline-*, min-block-*, max-block-*, block-*
    if let Some(rest) = token.strip_prefix("min-w-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_min_width(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("max-w-") {
        let len = parse_size_length(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_max_width(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("min-h-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_min_height(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("max-h-") {
        let len = parse_size_length(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_max_height(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("min-inline-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_min_inline_size(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("max-inline-") {
        let len = parse_size_length(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_max_inline_size(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("inline-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_inline_size(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("min-block-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_min_block_size(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("max-block-") {
        let len = parse_size_length(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_max_block_size(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("block-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_block_size(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("w-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_width(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("h-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_height(len);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("size-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_width(len);
        style.set_height(len);
        return Ok(());
    }

    // Gradient color stops: from-*, via-*, to-*
    if let Some(rest) = token.strip_prefix("from-") {
        if rest == "inherit" {
            style.set_bg_from_color_keyword(BgColorKeyword::Inherit);
            return Ok(());
        }
        if rest == "current" {
            style.set_bg_from_color_keyword(BgColorKeyword::Current);
            return Ok(());
        }
        if let Some(pct) = parse_grad_stop_pct(rest) {
            style.set_bg_from_pos(pct);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_bg_from_color(color);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(rest) = token.strip_prefix("via-") {
        if rest == "inherit" {
            style.set_bg_via_color_keyword(BgColorKeyword::Inherit);
            return Ok(());
        }
        if rest == "current" {
            style.set_bg_via_color_keyword(BgColorKeyword::Current);
            return Ok(());
        }
        if let Some(pct) = parse_grad_stop_pct(rest) {
            style.set_bg_via_pos(pct);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_bg_via_color(color);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(rest) = token.strip_prefix("to-") {
        if rest == "inherit" {
            style.set_bg_to_color_keyword(BgColorKeyword::Inherit);
            return Ok(());
        }
        if rest == "current" {
            style.set_bg_to_color_keyword(BgColorKeyword::Current);
            return Ok(());
        }
        if let Some(pct) = parse_grad_stop_pct(rest) {
            style.set_bg_to_pos(pct);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_bg_to_color(color);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Background arbitrary position, size, image, or color: bg-*
    if let Some(inner) = token
        .strip_prefix("bg-position-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let (x, y) = parse_bg_position_arbitrary(inner)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_bg_position_coords(x, y);
        return Ok(());
    }
    if let Some(inner) = token
        .strip_prefix("bg-size-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let (w, h) = parse_bg_size_arbitrary(inner)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_bg_size_custom(w, h);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("bg-") {
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some(len_inner) = inner.strip_prefix("length:") {
                let (w, h) = parse_bg_size_arbitrary(len_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_bg_size_custom(w, h);
                return Ok(());
            }
            if let Some(pos_inner) = inner.strip_prefix("position:") {
                let (x, y) = parse_bg_position_arbitrary(pos_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_bg_position_coords(x, y);
                return Ok(());
            }
            if inner.starts_with("url(")
                || inner.starts_with("linear-gradient(")
                || inner.starts_with("radial-gradient(")
                || inner.starts_with("conic-gradient(")
            {
                let decoded = decode_tailwind_arbitrary_str(inner);
                style.set_bg_image_str(&decoded);
                return Ok(());
            }
        }
        let color = parse_color_token(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_bg(color);
        return Ok(());
    }

    // Opacity: opacity-*
    if let Some(rest) = token.strip_prefix("opacity-") {
        let op = parse_opacity(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_opacity(op);
        return Ok(());
    }

    // Per-side, logical, and uniform border widths & colors: border-t/r/b/l/x/y/s/e-*, border-*
    for (prefix, mask) in [
        ("border-t-", 0b0001u8),
        ("border-r-", 0b0010u8),
        ("border-b-", 0b0100u8),
        ("border-l-", 0b1000u8),
        ("border-x-", 0b1010u8),
        ("border-y-", 0b0101u8),
        ("border-s-", 0b1000u8),
        ("border-e-", 0b0010u8),
    ] {
        if let Some(rest) = token.strip_prefix(prefix) {
            if rest == "inherit" {
                style.set_border_side_color_keyword(mask, BorderColorKeyword::Inherit);
                return Ok(());
            }
            if rest == "current" {
                style.set_border_side_color_keyword(mask, BorderColorKeyword::Current);
                return Ok(());
            }
            if let Some(w) = parse_border_width(rest) {
                style.set_border_widths(
                    ((mask & 1) != 0).then_some(w),
                    ((mask & 2) != 0).then_some(w),
                    ((mask & 4) != 0).then_some(w),
                    ((mask & 8) != 0).then_some(w),
                );
                return Ok(());
            }
            if let Some(color) = parse_color_token(rest) {
                style.set_border_side_color(mask, color);
                return Ok(());
            }
            return Err(ParseError::unknown(raw_token));
        }
    }
    // Section 10 Tables (#140..#143) MUST run before generic `border-*` color/width match!
    if (matches!(
        token,
        "border-collapse"
            | "border-separate"
            | "table-auto"
            | "table-fixed"
            | "caption-top"
            | "caption-bottom"
    ) || token.starts_with("border-spacing-"))
        && try_apply_table_transform_token(style, token, raw_token)?
    {
        return Ok(());
    }

    if let Some(rest) = token.strip_prefix("border-") {
        if let Some(w) = parse_border_width(rest) {
            style.set_border_widths(Some(w), Some(w), Some(w), Some(w));
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_border_color(color);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Outline width & color: outline-*
    if let Some(rest) = token.strip_prefix("outline-") {
        if let Some(w) = parse_border_width(rest) {
            style.set_outline_width(w);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_outline_color(OutlineColor::Color(color));
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Ring width & color: ring-*
    if let Some(rest) = token.strip_prefix("ring-") {
        if let Some(w) = parse_ring_width(rest) {
            style.set_ring_width(w);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_ring_color(color);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Dividers: divide-y-*, divide-x-*, divide-<color>
    if let Some(rest) = token.strip_prefix("divide-y-") {
        let w = parse_border_width(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_divide_y(w);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("divide-x-") {
        let w = parse_border_width(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_divide_x(w);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("divide-") {
        let color = parse_color_token(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_divide_color(color);
        return Ok(());
    }

    // Font stretch: font-stretch-*
    if let Some(rest) = token.strip_prefix("font-stretch-") {
        let fs = parse_font_stretch(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_font_stretch(fs);
        return Ok(());
    }

    // Font feature settings: font-features-[...]
    if let Some(inner) = token
        .strip_prefix("font-features-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        if inner.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        let val = decode_tailwind_arbitrary_str(inner);
        style.set_text_str(TextStrSlot::FontFeatureSettings, &val);
        return Ok(());
    }

    // Arbitrary font weight `font-[550]` or arbitrary font family `font-['Inter']` / `font-[Georgia]`
    if let Some(inner) = token
        .strip_prefix("font-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        if inner.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        if let Ok(w) = inner.parse::<u16>() {
            if (1..=1000).contains(&w) {
                style.set_font_weight(FontWeight::Custom(w));
                return Ok(());
            }
            return Err(ParseError::unknown(raw_token));
        }
        let fam = decode_font_family_arbitrary(inner);
        style.set_text_str(TextStrSlot::FontFamilyCustom, &fam);
        return Ok(());
    }

    // Line clamp: line-clamp-1..6, line-clamp-<n>, line-clamp-[<n>]
    if let Some(rest) = token.strip_prefix("line-clamp-") {
        let n = parse_positive_u16_or_arbitrary(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_line_clamp(LineClamp::Lines(n));
        return Ok(());
    }

    // List style image: list-image-[...]
    if let Some(inner) = token
        .strip_prefix("list-image-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        if inner.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        let val = decode_tailwind_arbitrary_str(inner);
        style.set_text_str(TextStrSlot::ListStyleImage, &val);
        return Ok(());
    }

    // List style type arbitrary: list-[...]
    if let Some(inner) = token
        .strip_prefix("list-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        if inner.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        let val = decode_tailwind_arbitrary_str(inner);
        style.set_text_str(TextStrSlot::ListStyleTypeCustom, &val);
        return Ok(());
    }

    // Text decoration thickness or color: decoration-*
    if let Some(rest) = token.strip_prefix("decoration-") {
        if let Some(th) = parse_decoration_thickness(rest) {
            style.set_decoration_thickness(th);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_decoration_color(DecorationColor::Color(color));
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Tab size: canonical Tailwind v4 `tab-<n>` / `tab-[<n>]` and `tab-size-<n>` / `tab-size-[<n>]` alias
    if let Some(rest) = token
        .strip_prefix("tab-size-")
        .or_else(|| token.strip_prefix("tab-"))
    {
        let n = parse_u8_or_arbitrary(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_tab_size(n);
        return Ok(());
    }

    // Vertical align arbitrary: align-[...]
    if let Some(inner) = token
        .strip_prefix("align-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let px = parse_signed_css_px(inner).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_vertical_align(VerticalAlign::Px(px));
        return Ok(());
    }

    // Content arbitrary: content-['...'] / content-["..."]
    if let Some(inner) = token
        .strip_prefix("content-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let val = decode_quoted_content(inner).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_text_str(TextStrSlot::Content, &val);
        return Ok(());
    }

    // Line-height: leading-*
    if let Some(rest) = token.strip_prefix("leading-") {
        let lh = parse_line_height(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_line_height(lh);
        return Ok(());
    }

    // Text Shadow (#107) MUST be matched BEFORE `text-*`!
    if let Some(rest) = token.strip_prefix("text-shadow-") {
        apply_text_shadow_rest(style, rest, raw_token)?;
        return Ok(());
    }

    // Typography: text-* (size+paired line-height, size/leading modifier, or color)
    if let Some(rest) = token.strip_prefix("text-") {
        if let Some((lhs, rhs)) = split_top_level_slash(rest) {
            if let Some((sz, paired_lh)) = parse_font_size(lhs) {
                let lh = parse_line_height(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                style.set_font_size(sz, paired_lh);
                style.set_line_height(lh);
                return Ok(());
            }
        }
        if let Some((sz, paired_lh)) = parse_font_size(rest) {
            style.set_font_size(sz, paired_lh);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            style.set_text_color(color);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Shadows (#106): shadow-* (presets, /alpha, colors, initial/inherit/current/transparent, arbitrary)
    if let Some(rest) = token.strip_prefix("shadow-") {
        apply_outer_shadow_rest(style, rest, raw_token)?;
        return Ok(());
    }

    // Section 9: Filters & Backdrop Filters (#120..#139)
    if try_apply_filter_token(style, token, raw_token)? {
        return Ok(());
    }

    // Section 10 Tables (#140..#143) & Section 12 Transforms + Zoom (#150..#160)
    if try_apply_table_transform_token(style, token, raw_token)? {
        return Ok(());
    }

    // Section 11 Transitions & Animation (#144..#149), Section 14 SVG (#181..#183), Section 15 A11y (#184)
    if try_apply_motion_svg_a11y_token(style, token, raw_token)? {
        return Ok(());
    }

    // Section 13 Interactivity (#161..#180)
    if try_apply_interactivity_token(style, token, raw_token)? {
        return Ok(());
    }

    Err(ParseError::unknown(raw_token))
}

/// Parses uniform, physical, and logical Tailwind radius classes into `[tl, tr, br, bl]` overrides.
fn parse_rounded_token(token: &str) -> Option<[Option<f32>; 4]> {
    match token {
        "rounded" => return Some([Some(6.0), Some(6.0), Some(6.0), Some(6.0)]),
        "rounded-t" => return Some([Some(6.0), Some(6.0), None, None]),
        "rounded-r" | "rounded-e" => return Some([None, Some(6.0), Some(6.0), None]),
        "rounded-b" => return Some([None, None, Some(6.0), Some(6.0)]),
        "rounded-l" | "rounded-s" => return Some([Some(6.0), None, None, Some(6.0)]),
        "rounded-tl" | "rounded-ss" => return Some([Some(6.0), None, None, None]),
        "rounded-tr" | "rounded-se" => return Some([None, Some(6.0), None, None]),
        "rounded-br" | "rounded-ee" => return Some([None, None, Some(6.0), None]),
        "rounded-bl" | "rounded-es" => return Some([None, None, None, Some(6.0)]),
        _ => {}
    }

    let rest = token.strip_prefix("rounded-")?;
    if let Some(r_tok) = rest.strip_prefix("tl-").or_else(|| rest.strip_prefix("ss-")) {
        let r = parse_border_radius(r_tok)?;
        return Some([Some(r), None, None, None]);
    }
    if let Some(r_tok) = rest.strip_prefix("tr-").or_else(|| rest.strip_prefix("se-")) {
        let r = parse_border_radius(r_tok)?;
        return Some([None, Some(r), None, None]);
    }
    if let Some(r_tok) = rest.strip_prefix("br-").or_else(|| rest.strip_prefix("ee-")) {
        let r = parse_border_radius(r_tok)?;
        return Some([None, None, Some(r), None]);
    }
    if let Some(r_tok) = rest.strip_prefix("bl-").or_else(|| rest.strip_prefix("es-")) {
        let r = parse_border_radius(r_tok)?;
        return Some([None, None, None, Some(r)]);
    }
    if let Some(r_tok) = rest.strip_prefix("t-") {
        let r = parse_border_radius(r_tok)?;
        return Some([Some(r), Some(r), None, None]);
    }
    if let Some(r_tok) = rest.strip_prefix("r-").or_else(|| rest.strip_prefix("e-")) {
        let r = parse_border_radius(r_tok)?;
        return Some([None, Some(r), Some(r), None]);
    }
    if let Some(r_tok) = rest.strip_prefix("b-") {
        let r = parse_border_radius(r_tok)?;
        return Some([None, None, Some(r), Some(r)]);
    }
    if let Some(r_tok) = rest.strip_prefix("l-").or_else(|| rest.strip_prefix("s-")) {
        let r = parse_border_radius(r_tok)?;
        return Some([Some(r), None, None, Some(r)]);
    }

    let r = parse_border_radius(rest)?;
    Some([Some(r), Some(r), Some(r), Some(r)])
}

/// Parses a signed positioning offset (`0`, `1.5`, `4`, `1/2`, `2/3`, `full`, `auto`, `[10px]`, `[-6px]`) with optional negation.
fn gcd_u16(mut a: u16, mut b: u16) -> u16 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1)
}

fn percent_to_offset(pct: f32) -> Option<IssOffset> {
    if !pct.is_finite() {
        return None;
    }
    // Store percentage as a reduced Fraction (up to 0.1% precision, exact for integers like 50% -> 1/2).
    let scaled = (pct * 10.0).round();
    if scaled < i16::MIN as f32 || scaled > i16::MAX as f32 {
        return None;
    }
    let num = scaled as i16;
    let g = gcd_u16(num.unsigned_abs(), 1000);
    Some(IssOffset::Fraction(num / (g as i16), 1000 / g))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CalcUnit {
    Px,
    Percent,
    Deg,
}

#[derive(Clone, Copy)]
struct CalcVal {
    v: f32,
    has_unit: bool,
}

fn eval_css_calc(raw: &str, unit: CalcUnit) -> Option<f32> {
    let decoded = decode_tailwind_arbitrary_str(raw);
    let trimmed = decoded.trim();
    let inner = trimmed.strip_prefix("calc(")?.strip_suffix(')')?.trim();
    if inner.is_empty() {
        return None;
    }
    let bytes = inner.as_bytes();
    let mut pos = 0usize;
    let res = parse_calc_add_sub(bytes, &mut pos, unit, 0)?;
    skip_ws(bytes, &mut pos);
    if pos != bytes.len() || !res.v.is_finite() || (!res.has_unit && res.v != 0.0) {
        return None;
    }
    Some(res.v)
}

fn skip_ws(b: &[u8], pos: &mut usize) {
    while *pos < b.len() && b[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
}

fn parse_calc_add_sub(b: &[u8], pos: &mut usize, unit: CalcUnit, depth: u8) -> Option<CalcVal> {
    if depth > 16 {
        return None;
    }
    let mut lhs = parse_calc_mul_div(b, pos, unit, depth + 1)?;
    loop {
        skip_ws(b, pos);
        if *pos >= b.len() {
            break;
        }
        let op = b[*pos];
        if op != b'+' && op != b'-' {
            break;
        }
        *pos += 1;
        let rhs = parse_calc_mul_div(b, pos, unit, depth + 1)?;
        lhs.v = if op == b'+' { lhs.v + rhs.v } else { lhs.v - rhs.v };
        lhs.has_unit = lhs.has_unit || rhs.has_unit;
    }
    Some(lhs)
}

fn parse_calc_mul_div(b: &[u8], pos: &mut usize, unit: CalcUnit, depth: u8) -> Option<CalcVal> {
    let mut lhs = parse_calc_unary(b, pos, unit, depth + 1)?;
    loop {
        skip_ws(b, pos);
        if *pos >= b.len() {
            break;
        }
        let op = b[*pos];
        if op != b'*' && op != b'/' {
            break;
        }
        *pos += 1;
        let rhs = parse_calc_unary(b, pos, unit, depth + 1)?;
        if op == b'*' {
            lhs.v *= rhs.v;
            lhs.has_unit = lhs.has_unit || rhs.has_unit;
        } else {
            if rhs.v.abs() < 1e-12 {
                return None;
            }
            lhs.v /= rhs.v;
        }
    }
    Some(lhs)
}

fn parse_calc_unary(b: &[u8], pos: &mut usize, unit: CalcUnit, depth: u8) -> Option<CalcVal> {
    skip_ws(b, pos);
    if *pos >= b.len() {
        return None;
    }
    if b[*pos] == b'+' {
        *pos += 1;
        return parse_calc_unary(b, pos, unit, depth + 1);
    }
    if b[*pos] == b'-' {
        *pos += 1;
        let mut inner = parse_calc_unary(b, pos, unit, depth + 1)?;
        inner.v = -inner.v;
        return Some(inner);
    }
    if b[*pos] == b'(' {
        *pos += 1;
        let inner = parse_calc_add_sub(b, pos, unit, depth + 1)?;
        skip_ws(b, pos);
        if *pos >= b.len() || b[*pos] != b')' {
            return None;
        }
        *pos += 1;
        return Some(inner);
    }
    let num_start = *pos;
    let mut has_digit = false;
    while *pos < b.len() && (b[*pos].is_ascii_digit() || b[*pos] == b'.') {
        if b[*pos].is_ascii_digit() {
            has_digit = true;
        }
        *pos += 1;
    }
    if !has_digit {
        return None;
    }
    let num_str = core::str::from_utf8(&b[num_start..*pos]).ok()?;
    let n: f32 = num_str.parse().ok()?;
    if !n.is_finite() {
        return None;
    }
    let unit_start = *pos;
    while *pos < b.len() && (b[*pos].is_ascii_alphabetic() || b[*pos] == b'%') {
        *pos += 1;
    }
    let suffix = core::str::from_utf8(&b[unit_start..*pos]).ok()?;
    match (unit, suffix) {
        (_, "") => Some(CalcVal { v: n, has_unit: false }),
        (CalcUnit::Px, "px") => Some(CalcVal { v: n, has_unit: true }),
        (CalcUnit::Px, "rem" | "em") => Some(CalcVal { v: n * 16.0, has_unit: true }),
        (CalcUnit::Percent, "%") => Some(CalcVal { v: n, has_unit: true }),
        (CalcUnit::Deg, "deg") => Some(CalcVal { v: n, has_unit: true }),
        (CalcUnit::Deg, "turn") => Some(CalcVal { v: n * 360.0, has_unit: true }),
        (CalcUnit::Deg, "grad") => Some(CalcVal { v: n * 0.9, has_unit: true }),
        (CalcUnit::Deg, "rad") => Some(CalcVal { v: n.to_degrees(), has_unit: true }),
        _ => None,
    }
}

/// Parses a signed positioning offset (`0`, `1.5`, `4`, `1/2`, `2/3`, `full`, `auto`, `[10px]`, `[1rem]`, `[50%]`, `[calc(...)]`) with optional negation.
fn parse_signed_offset(token: &str, negated: bool) -> Option<IssOffset> {
    if !negated && token == "auto" {
        return Some(IssOffset::Auto);
    }
    if token == "full" {
        return Some(IssOffset::Fraction(if negated { -1 } else { 1 }, 1));
    }
    if !token.starts_with('[') {
        if let Some((n_str, d_str)) = token.split_once('/') {
            let n: i16 = n_str.parse().ok()?;
            let d: u16 = d_str.parse().ok()?;
            if n > 0 && d > 0 {
                return Some(IssOffset::Fraction(if negated { -n } else { n }, d));
            }
            return None;
        }
    }
    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let s = inner.trim();
        if let Some(pct_str) = s.strip_suffix('%') {
            let p: f32 = pct_str.trim().parse().ok()?;
            return percent_to_offset(if negated { -p } else { p });
        }
        if let Some(p) = eval_css_calc(s, CalcUnit::Percent) {
            return percent_to_offset(if negated { -p } else { p });
        }
        if let Some(px) = parse_signed_css_px(s) {
            return Some(IssOffset::Px(if negated { -px } else { px }));
        }
        return None;
    }
    let px = parse_spacing_value(token)?;
    Some(IssOffset::Px(if negated { -px } else { px }))
}

fn parse_z_index(token: &str, negated: bool) -> Option<ZIndex> {
    if !negated && token == "auto" {
        return Some(ZIndex::Auto);
    }
    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let v = inner.parse::<i16>().ok()?;
        return Some(ZIndex::Value(if negated { -v } else { v }));
    }
    let base: i16 = match token {
        "0" => 0,
        "10" => 10,
        "20" => 20,
        "30" => 30,
        "40" => 40,
        "50" => 50,
        _ => return None,
    };
    Some(ZIndex::Value(if negated { -base } else { base }))
}

/// Parses a Tailwind v4 spacing scale token (`px`, numeric multiplier `0`, `0.5`, `4`, `17`, ..., or arbitrary `[Npx]` / `[Nrem]` / `[calc(...)]`) into pixels (`1 = 4px`).
pub fn parse_spacing_value(token: &str) -> Option<f32> {
    if token == "px" {
        return Some(1.0);
    }
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    if let Some(rem) = parse_arbitrary_rem(token) {
        return Some(rem * 16.0);
    }
    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(px) = eval_css_calc(inner, CalcUnit::Px) {
            return (px.is_finite() && px >= 0.0).then_some(px);
        }
    }
    let units = parse_nonneg_decimal_token(token)?;
    Some(units * 4.0)
}

fn parse_signed_spacing_value(token: &str, negated: bool) -> Option<f32> {
    if let Some(px) = parse_signed_arbitrary_length_px(token) {
        return Some(if negated { -px } else { px });
    }
    let px = parse_spacing_value(token)?;
    Some(if negated { -px } else { px })
}

fn parse_nonneg_decimal_token(token: &str) -> Option<f32> {
    if token.is_empty() {
        return None;
    }
    let mut dot_count = 0usize;
    let mut has_digit = false;
    for b in token.bytes() {
        if b.is_ascii_digit() {
            has_digit = true;
        } else if b == b'.' {
            dot_count += 1;
            if dot_count > 1 {
                return None;
            }
        } else {
            return None;
        }
    }
    if !has_digit {
        return None;
    }
    let v: f32 = token.parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some(v)
}

fn parse_arbitrary_rem(token: &str) -> Option<f32> {
    let inner = token.strip_prefix('[')?.strip_suffix(']')?;
    let num_str = inner.strip_suffix("rem")?;
    let v: f32 = num_str.parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some(v)
}

fn parse_signed_arbitrary_length_px(token: &str) -> Option<f32> {
    let inner = token.strip_prefix('[')?.strip_suffix(']')?;
    parse_signed_css_px(inner)
}

fn parse_signed_css_px(inner: &str) -> Option<f32> {
    let s = inner.trim();
    if let Some(px) = eval_css_calc(s, CalcUnit::Px) {
        return Some(px);
    }
    if let Some(num_str) = s.strip_suffix("px") {
        let v: f32 = num_str.parse().ok()?;
        return v.is_finite().then_some(v);
    }
    if let Some(num_str) = s.strip_suffix("rem") {
        let v: f32 = num_str.parse().ok()?;
        return v.is_finite().then_some(v * 16.0);
    }
    if s == "0" {
        return Some(0.0);
    }
    None
}

fn parse_size_length(token: &str, allow_none: bool) -> Option<IssLength> {
    match token {
        "full" => return Some(IssLength::Full),
        "auto" => return Some(IssLength::Auto),
        "none" if allow_none => return Some(IssLength::Auto),
        "min" => return Some(IssLength::MinContent),
        "max" => return Some(IssLength::MaxContent),
        "fit" => return Some(IssLength::FitContent),
        "screen" => return Some(IssLength::Screen),
        "svw" => return Some(IssLength::Svw),
        "lvw" => return Some(IssLength::Lvw),
        "dvw" => return Some(IssLength::Dvw),
        "svh" => return Some(IssLength::Svh),
        "lvh" => return Some(IssLength::Lvh),
        "dvh" => return Some(IssLength::Dvh),
        "3xs" => return Some(IssLength::Px(256.0)),
        "2xs" => return Some(IssLength::Px(288.0)),
        "xs" => return Some(IssLength::Px(320.0)),
        "sm" => return Some(IssLength::Px(384.0)),
        "md" => return Some(IssLength::Px(448.0)),
        "lg" => return Some(IssLength::Px(512.0)),
        "xl" => return Some(IssLength::Px(576.0)),
        "2xl" => return Some(IssLength::Px(672.0)),
        "3xl" => return Some(IssLength::Px(768.0)),
        "4xl" => return Some(IssLength::Px(896.0)),
        "5xl" => return Some(IssLength::Px(1024.0)),
        "6xl" => return Some(IssLength::Px(1152.0)),
        "7xl" => return Some(IssLength::Px(1280.0)),
        "prose" => return Some(IssLength::Ch(65.0)),
        _ => {}
    }

    if !token.starts_with('[') {
        if let Some((n_str, d_str)) = token.split_once('/') {
            let n: u16 = n_str.parse().ok()?;
            let d: u16 = d_str.parse().ok()?;
            if n > 0 && d > 0 {
                return Some(IssLength::Fraction(n, d));
            }
            return None;
        }
    }

    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(pct) = eval_css_calc(inner, CalcUnit::Percent) {
            return (pct.is_finite() && pct >= 0.0).then_some(IssLength::Percent(pct));
        }
        if let Some(pct_str) = inner.strip_suffix('%') {
            let v: f32 = pct_str.parse().ok()?;
            return (v.is_finite() && v >= 0.0).then_some(IssLength::Percent(v));
        }
        if let Some(ch_str) = inner.strip_suffix("ch") {
            let v: f32 = ch_str.parse().ok()?;
            return (v.is_finite() && v >= 0.0).then_some(IssLength::Ch(v));
        }
        if inner == "100vw" || inner == "100vh" {
            return Some(IssLength::Screen);
        }
        if inner == "100svw" { return Some(IssLength::Svw); }
        if inner == "100lvw" { return Some(IssLength::Lvw); }
        if inner == "100dvw" { return Some(IssLength::Dvw); }
        if inner == "100svh" { return Some(IssLength::Svh); }
        if inner == "100lvh" { return Some(IssLength::Lvh); }
        if inner == "100dvh" { return Some(IssLength::Dvh); }
        if inner == "min-content" { return Some(IssLength::MinContent); }
        if inner == "max-content" { return Some(IssLength::MaxContent); }
        if inner == "fit-content" { return Some(IssLength::FitContent); }
    }

    parse_spacing_value(token).map(IssLength::Px)
}

fn parse_arbitrary_px(token: &str) -> Option<f32> {
    let inner = token.strip_prefix('[')?.strip_suffix(']')?;
    let num_str = inner.strip_suffix("px")?;
    let v: f32 = num_str.parse().ok()?;
    if v.is_finite() && v >= 0.0 {
        Some(v)
    } else {
        None
    }
}

fn parse_arbitrary_number(token: &str) -> Option<f32> {
    let inner = token.strip_prefix('[')?.strip_suffix(']')?;
    let v: f32 = inner.parse().ok()?;
    if v.is_finite() && v > 0.0 {
        Some(v)
    } else {
        None
    }
}

fn parse_border_width(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    if let Some(rem) = parse_arbitrary_rem(token) {
        return Some(rem * 16.0);
    }
    if !token.is_empty() && token.bytes().all(|b| b.is_ascii_digit()) {
        let n: u16 = token.parse().ok()?;
        return Some(f32::from(n));
    }
    None
}

fn parse_outline_offset(token: &str, negated: bool) -> Option<f32> {
    if let Some(px) = parse_signed_arbitrary_length_px(token) {
        return Some(if negated { -px } else { px });
    }
    if !token.is_empty() && token.bytes().all(|b| b.is_ascii_digit()) {
        let n: u16 = token.parse().ok()?;
        let base = f32::from(n);
        return Some(if negated { -base } else { base });
    }
    None
}

fn split_gradient_interp(rest: &str) -> Option<(&str, Option<GradientInterp>)> {
    let mut depth: i32 = 0;
    let mut slash_pos: Option<usize> = None;
    for (idx, b) in rest.bytes().enumerate() {
        match b {
            b'[' => depth += 1,
            b']' => depth -= 1,
            b'/' if depth == 0 => {
                slash_pos = Some(idx);
                break;
            }
            _ => {}
        }
    }
    match slash_pos {
        Some(pos) => {
            let core = &rest[..pos];
            let m = &rest[pos + 1..];
            let interp = match m {
                "oklab" => GradientInterp::Oklab,
                "oklch" => GradientInterp::Oklch,
                "srgb" => GradientInterp::Srgb,
                "hsl" => GradientInterp::Hsl,
                "longer" | "oklch-longer" => GradientInterp::OklchLonger,
                "shorter" | "oklch-shorter" => GradientInterp::OklchShorter,
                "increasing" | "oklch-increasing" => GradientInterp::OklchIncreasing,
                "decreasing" | "oklch-decreasing" => GradientInterp::OklchDecreasing,
                "hsl-longer" => GradientInterp::HslLonger,
                "hsl-shorter" => GradientInterp::HslShorter,
                "hsl-increasing" => GradientInterp::HslIncreasing,
                "hsl-decreasing" => GradientInterp::HslDecreasing,
                _ => return None,
            };
            Some((core, Some(interp)))
        }
        None => Some((rest, None)),
    }
}

fn parse_bg_linear_dir(core: &str) -> Option<GradientDirection> {
    match core {
        "to-t" => Some(GradientDirection::ToT),
        "to-tr" => Some(GradientDirection::ToTr),
        "to-r" => Some(GradientDirection::ToR),
        "to-br" => Some(GradientDirection::ToBr),
        "to-b" => Some(GradientDirection::ToB),
        "to-bl" => Some(GradientDirection::ToBl),
        "to-l" => Some(GradientDirection::ToL),
        "to-tl" => Some(GradientDirection::ToTl),
        _ => None,
    }
}

fn parse_css_linear_dir_phrase(s: &str) -> Option<GradientDirection> {
    match s {
        "to top" => Some(GradientDirection::ToT),
        "to top right" | "to right top" => Some(GradientDirection::ToTr),
        "to right" => Some(GradientDirection::ToR),
        "to bottom right" | "to right bottom" => Some(GradientDirection::ToBr),
        "to bottom" => Some(GradientDirection::ToB),
        "to bottom left" | "to left bottom" => Some(GradientDirection::ToBl),
        "to left" => Some(GradientDirection::ToL),
        "to top left" | "to left top" => Some(GradientDirection::ToTl),
        _ => None,
    }
}

fn parse_css_angle_deg(s: &str) -> Option<f32> {
    if let Some(deg) = eval_css_calc(s, CalcUnit::Deg) {
        return Some(deg);
    }
    if let Some(n) = s.strip_suffix("deg") {
        let v: f32 = n.trim().parse().ok()?;
        return v.is_finite().then_some(v);
    }
    if let Some(n) = s.strip_suffix("turn") {
        let v: f32 = n.trim().parse().ok()?;
        return v.is_finite().then_some(v * 360.0);
    }
    if let Some(n) = s.strip_suffix("grad") {
        let v: f32 = n.trim().parse().ok()?;
        return v.is_finite().then_some(v * 0.9);
    }
    if let Some(n) = s.strip_suffix("rad") {
        let v: f32 = n.trim().parse().ok()?;
        return v.is_finite().then_some(v.to_degrees());
    }
    let v: f32 = s.trim().parse().ok()?;
    v.is_finite().then_some(v)
}

fn parse_bg_coord_token(tok: &str, vertical: bool) -> Option<BgCoord> {
    match tok {
        "left" if !vertical => return Some(BgCoord::Percent(0.0)),
        "right" if !vertical => return Some(BgCoord::Percent(100.0)),
        "top" if vertical => return Some(BgCoord::Percent(0.0)),
        "bottom" if vertical => return Some(BgCoord::Percent(100.0)),
        "center" => return Some(BgCoord::Percent(50.0)),
        _ => {}
    }
    if let Some(pct) = tok.strip_suffix('%') {
        let v: f32 = pct.parse().ok()?;
        return v.is_finite().then_some(BgCoord::Percent(v));
    }
    if let Some(px) = parse_signed_css_px(tok) {
        return Some(BgCoord::Px(px));
    }
    None
}

fn parse_bg_coord_pair(parts: &[&str]) -> Option<(BgCoord, BgCoord)> {
    match parts {
        [single] => {
            if *single == "top" {
                Some((BgCoord::Percent(50.0), BgCoord::Percent(0.0)))
            } else if *single == "bottom" {
                Some((BgCoord::Percent(50.0), BgCoord::Percent(100.0)))
            } else if *single == "left" {
                Some((BgCoord::Percent(0.0), BgCoord::Percent(50.0)))
            } else if *single == "right" {
                Some((BgCoord::Percent(100.0), BgCoord::Percent(50.0)))
            } else if *single == "center" {
                Some((BgCoord::Percent(50.0), BgCoord::Percent(50.0)))
            } else {
                let x = parse_bg_coord_token(single, false)?;
                Some((x, BgCoord::Percent(50.0)))
            }
        }
        [a, b] => {
            if (*a == "top" || *a == "bottom") && (*b == "left" || *b == "right" || *b == "center") {
                let x = parse_bg_coord_token(b, false)?;
                let y = parse_bg_coord_token(a, true)?;
                Some((x, y))
            } else {
                let x = parse_bg_coord_token(a, false)?;
                let y = parse_bg_coord_token(b, true)?;
                Some((x, y))
            }
        }
        _ => None,
    }
}

fn parse_bg_position_arbitrary(inner: &str) -> Option<(BgCoord, BgCoord)> {
    let decoded = decode_tailwind_arbitrary_str(inner);
    let parts: Vec<&str> = decoded.split_whitespace().collect();
    parse_bg_coord_pair(&parts)
}

fn parse_bg_size_dim(tok: &str) -> Option<BgSizeDim> {
    if tok == "auto" {
        return Some(BgSizeDim::Auto);
    }
    if let Some(pct) = tok.strip_suffix('%') {
        let v: f32 = pct.parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(BgSizeDim::Percent(v));
    }
    if let Some(px) = parse_signed_css_px(tok) {
        return (px >= 0.0).then_some(BgSizeDim::Px(px));
    }
    None
}

fn parse_bg_size_arbitrary(inner: &str) -> Option<(BgSizeDim, BgSizeDim)> {
    let decoded = decode_tailwind_arbitrary_str(inner);
    let parts: Vec<&str> = decoded.split_whitespace().collect();
    match parts.as_slice() {
        [w] => Some((parse_bg_size_dim(w)?, BgSizeDim::Auto)),
        [w, h] => Some((parse_bg_size_dim(w)?, parse_bg_size_dim(h)?)),
        _ => None,
    }
}

type RadialSpec = (Option<RadialShape>, Option<RadialExtent>, Option<(BgCoord, BgCoord)>);

fn parse_radial_arbitrary(inner: &str) -> Option<RadialSpec> {
    let decoded = decode_tailwind_arbitrary_str(inner);
    let tokens: Vec<&str> = decoded.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let mut shape = None;
    let mut extent = None;
    let mut at = None;
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i] {
            "circle" => {
                shape = Some(RadialShape::Circle);
                i += 1;
            }
            "ellipse" => {
                shape = Some(RadialShape::Ellipse);
                i += 1;
            }
            "closest-side" => {
                extent = Some(RadialExtent::ClosestSide);
                i += 1;
            }
            "farthest-side" => {
                extent = Some(RadialExtent::FarthestSide);
                i += 1;
            }
            "closest-corner" => {
                extent = Some(RadialExtent::ClosestCorner);
                i += 1;
            }
            "farthest-corner" => {
                extent = Some(RadialExtent::FarthestCorner);
                i += 1;
            }
            "at" => {
                let pos_parts = &tokens[i + 1..];
                at = Some(parse_bg_coord_pair(pos_parts)?);
                i = tokens.len();
            }
            _ => return None,
        }
    }
    Some((shape, extent, at))
}

fn parse_conic_arbitrary(inner: &str) -> Option<(f32, Option<(BgCoord, BgCoord)>)> {
    let decoded = decode_tailwind_arbitrary_str(inner);
    let tokens: Vec<&str> = decoded.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let mut deg = 0.0f32;
    let mut at = None;
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i] {
            "from" => {
                let next = *tokens.get(i + 1)?;
                deg = parse_css_angle_deg(next)?;
                i += 2;
            }
            "at" => {
                let pos_parts = &tokens[i + 1..];
                at = Some(parse_bg_coord_pair(pos_parts)?);
                i = tokens.len();
            }
            other => {
                deg = parse_css_angle_deg(other)?;
                i += 1;
            }
        }
    }
    Some((deg, at))
}

fn parse_grad_stop_pct(token: &str) -> Option<f32> {
    let inner = token
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(token);
    let pct_str = inner.strip_suffix('%')?;
    let v: f32 = pct_str.parse().ok()?;
    (v.is_finite() && (0.0..=100.0).contains(&v)).then_some(v)
}

fn parse_ring_width(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    if let Some(rem) = parse_arbitrary_rem(token) {
        return Some(rem * 16.0);
    }
    if !token.is_empty() && token.bytes().all(|b| b.is_ascii_digit()) {
        let n: u16 = token.parse().ok()?;
        return Some(f32::from(n));
    }
    None
}

fn parse_border_radius(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    if let Some(rem) = parse_arbitrary_rem(token) {
        return Some(rem * 16.0);
    }
    match token {
        "none" => Some(0.0),
        "xs" => Some(2.0),
        "sm" => Some(4.0),
        "md" => Some(6.0),
        "lg" => Some(8.0),
        "xl" => Some(12.0),
        "2xl" => Some(16.0),
        "3xl" => Some(24.0),
        "4xl" => Some(32.0),
        "full" => Some(9999.0),
        _ => None,
    }
}

/// Returns `(font_size_px, paired_line_height_marker)` per official Tailwind CSS v4 typography scale.
/// Positive paired values encode absolute px (`16..=40`); `-1.0` encodes relative `1.0` (`5xl..9xl`).
fn parse_font_size(token: &str) -> Option<(f32, Option<f32>)> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some((px, None));
    }
    if let Some(rem) = parse_arbitrary_rem(token) {
        return Some((rem * 16.0, None));
    }
    match token {
        "xs" => Some((12.0, Some(16.0))),
        "sm" => Some((14.0, Some(20.0))),
        "base" => Some((16.0, Some(24.0))),
        "lg" => Some((18.0, Some(28.0))),
        "xl" => Some((20.0, Some(28.0))),
        "2xl" => Some((24.0, Some(32.0))),
        "3xl" => Some((30.0, Some(36.0))),
        "4xl" => Some((36.0, Some(40.0))),
        "5xl" => Some((48.0, Some(-1.0))),
        "6xl" => Some((60.0, Some(-1.0))),
        "7xl" => Some((72.0, Some(-1.0))),
        "8xl" => Some((96.0, Some(-1.0))),
        "9xl" => Some((128.0, Some(-1.0))),
        _ => None,
    }
}

/// Parses Tailwind CSS v4 `leading-*` utilities.
fn parse_line_height(token: &str) -> Option<LineHeight> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(LineHeight::Absolute(px));
    }
    if let Some(rem) = parse_arbitrary_rem(token) {
        return Some(LineHeight::Absolute(rem * 16.0));
    }
    if let Some(rel) = parse_arbitrary_number(token) {
        return Some(LineHeight::Relative(rel));
    }
    match token {
        "none" => Some(LineHeight::Relative(1.0)),
        "tight" => Some(LineHeight::Relative(1.25)),
        "snug" => Some(LineHeight::Relative(1.375)),
        "normal" => Some(LineHeight::Relative(1.5)),
        "relaxed" => Some(LineHeight::Relative(1.625)),
        "loose" => Some(LineHeight::Relative(2.0)),
        _ => parse_nonneg_decimal_token(token).map(|u| LineHeight::Absolute(u * 4.0)),
    }
}

fn parse_font_stretch(token: &str) -> Option<FontStretch> {
    match token {
        "ultra-condensed" => return Some(FontStretch::UltraCondensed),
        "extra-condensed" => return Some(FontStretch::ExtraCondensed),
        "condensed" => return Some(FontStretch::Condensed),
        "semi-condensed" => return Some(FontStretch::SemiCondensed),
        "normal" => return Some(FontStretch::Normal),
        "semi-expanded" => return Some(FontStretch::SemiExpanded),
        "expanded" => return Some(FontStretch::Expanded),
        "extra-expanded" => return Some(FontStretch::ExtraExpanded),
        "ultra-expanded" => return Some(FontStretch::UltraExpanded),
        _ => {}
    }
    let inner = token
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(token);
    if let Some(pct_str) = inner.strip_suffix('%') {
        let pct: f32 = pct_str.parse().ok()?;
        if pct.is_finite() && (50.0..=200.0).contains(&pct) {
            if (pct - 62.5).abs() < 1e-3 {
                return Some(FontStretch::ExtraCondensed);
            }
            if (pct - 87.5).abs() < 1e-3 {
                return Some(FontStretch::SemiCondensed);
            }
            if (pct - 112.5).abs() < 1e-3 {
                return Some(FontStretch::SemiExpanded);
            }
            return Some(FontStretch::Percent(pct.round() as u16));
        }
    }
    None
}

fn parse_letter_spacing(token: &str, negated: bool) -> Option<LetterSpacing> {
    let base_em = match token {
        "tighter" => Some(-0.05_f32),
        "tight" => Some(-0.025_f32),
        "normal" => Some(0.0_f32),
        "wide" => Some(0.025_f32),
        "wider" => Some(0.05_f32),
        "widest" => Some(0.1_f32),
        _ => None,
    };
    if let Some(em) = base_em {
        return Some(LetterSpacing::Em(if negated { -em } else { em }));
    }
    let inner = token.strip_prefix('[')?.strip_suffix(']')?;
    if let Some(em_str) = inner.strip_suffix("em") {
        let v: f32 = em_str.parse().ok()?;
        if v.is_finite() {
            return Some(LetterSpacing::Em(if negated { -v } else { v }));
        }
    }
    if let Some(px) = parse_signed_css_px(inner) {
        return Some(LetterSpacing::Px(if negated { -px } else { px }));
    }
    None
}

fn parse_decoration_thickness(token: &str) -> Option<TextDecorationThickness> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(TextDecorationThickness::Px(px));
    }
    if let Some(rem) = parse_arbitrary_rem(token) {
        return Some(TextDecorationThickness::Px(rem * 16.0));
    }
    if token.bytes().all(|b| b.is_ascii_digit()) && !token.is_empty() {
        let n: u8 = token.parse().ok()?;
        return Some(TextDecorationThickness::Px(f32::from(n)));
    }
    None
}

fn parse_underline_offset(token: &str, negated: bool) -> Option<TextUnderlineOffset> {
    if !negated && token == "auto" {
        return Some(TextUnderlineOffset::Auto);
    }
    if let Some(px) = parse_signed_arbitrary_length_px(token) {
        return Some(TextUnderlineOffset::Px(if negated { -px } else { px }));
    }
    if token.bytes().all(|b| b.is_ascii_digit()) && !token.is_empty() {
        let n: u8 = token.parse().ok()?;
        let base = f32::from(n);
        return Some(TextUnderlineOffset::Px(if negated { -base } else { base }));
    }
    None
}

fn parse_u8_or_arbitrary(token: &str) -> Option<u8> {
    let inner = token
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(token);
    inner.parse::<u8>().ok()
}

fn decode_tailwind_arbitrary_str(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(&'_') = chars.peek() {
                chars.next();
                out.push('_');
                continue;
            }
        }
        if c == '_' {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

fn decode_font_family_arbitrary(inner: &str) -> String {
    let decoded = decode_tailwind_arbitrary_str(inner);
    let trimmed = decoded.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('\'') && trimmed.ends_with('\''))
            || (trimmed.starts_with('"') && trimmed.ends_with('"')))
    {
        return trimmed[1..trimmed.len() - 1].to_owned();
    }
    trimmed.to_owned()
}

fn decode_quoted_content(inner: &str) -> Option<String> {
    let trimmed = inner.trim();
    let unquoted = if trimmed.len() >= 2
        && ((trimmed.starts_with('\'') && trimmed.ends_with('\''))
            || (trimmed.starts_with('"') && trimmed.ends_with('"')))
    {
        &trimmed[1..trimmed.len() - 1]
    } else {
        return None;
    };
    Some(decode_tailwind_arbitrary_str(unquoted))
}

fn parse_shadow(token: &str) -> Option<ShadowPreset> {
    match token {
        "none" => Some(ShadowPreset::None),
        "2xs" => Some(ShadowPreset::TwoXs),
        "xs" => Some(ShadowPreset::Xs),
        "sm" => Some(ShadowPreset::Sm),
        "md" => Some(ShadowPreset::Md),
        "lg" => Some(ShadowPreset::Lg),
        "xl" => Some(ShadowPreset::Xl),
        "2xl" => Some(ShadowPreset::TwoXl),
        _ => None,
    }
}

fn parse_inset_shadow_preset(token: &str) -> Option<InsetShadowPreset> {
    match token {
        "none" => Some(InsetShadowPreset::None),
        "2xs" => Some(InsetShadowPreset::TwoXs),
        "xs" => Some(InsetShadowPreset::Xs),
        "sm" => Some(InsetShadowPreset::Sm),
        _ => None,
    }
}

fn parse_text_shadow_preset(token: &str) -> Option<TextShadowPreset> {
    match token {
        "none" => Some(TextShadowPreset::None),
        "2xs" => Some(TextShadowPreset::TwoXs),
        "xs" => Some(TextShadowPreset::Xs),
        "sm" => Some(TextShadowPreset::Sm),
        "md" => Some(TextShadowPreset::Md),
        "lg" => Some(TextShadowPreset::Lg),
        _ => None,
    }
}

fn parse_opacity(token: &str) -> Option<f32> {
    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(pct_str) = inner.strip_suffix('%') {
            let v: f32 = pct_str.parse().ok()?;
            return (v.is_finite() && (0.0..=100.0).contains(&v)).then_some(v / 100.0);
        }
        let v: f32 = inner.parse().ok()?;
        return (v.is_finite() && (0.0..=1.0).contains(&v)).then_some(v);
    }
    let v = parse_nonneg_decimal_token(token)?;
    (v <= 100.0).then_some(v / 100.0)
}

fn parse_alpha_modifier(rhs: &str) -> Option<f32> {
    parse_alpha_modifier_value(rhs)
}

fn split_top_level_slash(rest: &str) -> Option<(&str, &str)> {
    let mut depth: i32 = 0;
    for (idx, b) in rest.bytes().enumerate() {
        match b {
            b'[' | b'(' => depth += 1,
            b']' | b')' => depth = depth.saturating_sub(1),
            b'/' if depth == 0 => return Some((&rest[..idx], &rest[idx + 1..])),
            _ => {}
        }
    }
    None
}

fn split_ws_respecting_parens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth: i32 = 0;
    let mut start: Option<usize> = None;
    for (i, b) in s.bytes().enumerate() {
        match b {
            b'(' => {
                if start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            b')' => {
                depth = depth.saturating_sub(1);
            }
            b' ' | b'\t' | b'\n' | b'\r' if depth == 0 => {
                if let Some(st) = start.take() {
                    out.push(&s[st..i]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(i);
                }
            }
        }
    }
    if let Some(st) = start {
        out.push(&s[st..]);
    }
    out
}

fn parse_css_color_value(tok: &str) -> Option<IssColor> {
    parse_arbitrary_color(tok).or_else(|| parse_color_token(tok.trim()))
}

fn parse_arbitrary_shadow(inner: &str, allow_spread: bool) -> Option<(bool, CompactShadow)> {
    let decoded = decode_tailwind_arbitrary_str(inner);
    let mut parts = split_ws_respecting_parens(decoded.trim());
    if parts.len() < 2 {
        return None;
    }
    let mut is_inset = false;
    if parts.first() == Some(&"inset") {
        is_inset = true;
        parts.remove(0);
    } else if parts.last() == Some(&"inset") {
        is_inset = true;
        parts.pop();
    }
    let mut lengths: Vec<f32> = Vec::new();
    let mut color: Option<IssColor> = None;
    for p in parts {
        if let Some(px) = parse_signed_css_px(p) {
            lengths.push(px);
        } else if color.is_none() {
            color = Some(parse_css_color_value(p)?);
        } else {
            return None;
        }
    }
    let max_lens = if allow_spread { 4 } else { 3 };
    if lengths.len() < 2 || lengths.len() > max_lens {
        return None;
    }
    let dx = lengths[0];
    let dy = lengths[1];
    let blur = lengths.get(2).copied().unwrap_or(0.0).max(0.0);
    let spread = if allow_spread {
        lengths.get(3).copied().unwrap_or(0.0)
    } else {
        0.0
    };
    let col = color.unwrap_or(IssColor::rgba(0, 0, 0, 255));
    Some((is_inset, CompactShadow::from_px(dx, dy, blur, spread, col)))
}

fn apply_outer_shadow_rest<T: StyleSink>(
    sink: &mut T,
    rest: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    match rest {
        "initial" => {
            sink.set_shadow_color(ShadowColor::Initial);
            return Ok(());
        }
        "inherit" => {
            sink.set_shadow_color(ShadowColor::Inherit);
            return Ok(());
        }
        "current" => {
            sink.set_shadow_color(ShadowColor::Current);
            return Ok(());
        }
        _ => {}
    }
    if let Some((lhs, rhs)) = split_top_level_slash(rest) {
        if let Some(sh) = parse_shadow(lhs) {
            let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_shadow(sh);
            sink.set_shadow_alpha(a);
            return Ok(());
        }
        if let Some(inner) = lhs.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some(col_inner) = inner.strip_prefix("color:") {
                let c = parse_css_color_value(col_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.set_shadow_color(ShadowColor::Color(c.with_opacity(a)));
                return Ok(());
            }
            if let Some((is_inset, cs)) = parse_arbitrary_shadow(inner, true) {
                let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                if is_inset {
                    sink.set_inset_shadow_custom(cs);
                    sink.set_inset_shadow_alpha(a);
                } else {
                    sink.set_shadow_custom(cs);
                    sink.set_shadow_alpha(a);
                }
                return Ok(());
            }
        }
    }
    if let Some(sh) = parse_shadow(rest) {
        sink.set_shadow(sh);
        return Ok(());
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(col_inner) = inner.strip_prefix("color:") {
            let c =
                parse_css_color_value(col_inner).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some(c) = parse_css_color_value(inner) {
            sink.set_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some((is_inset, cs)) = parse_arbitrary_shadow(inner, true) {
            if is_inset {
                sink.set_inset_shadow_custom(cs);
            } else {
                sink.set_shadow_custom(cs);
            }
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(c) = parse_color_token(rest) {
        sink.set_shadow_color(ShadowColor::Color(c));
        return Ok(());
    }
    Err(ParseError::unknown(raw_token))
}

fn apply_inset_shadow_rest<T: StyleSink>(
    sink: &mut T,
    rest: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    match rest {
        "initial" => {
            sink.set_inset_shadow_color(ShadowColor::Initial);
            return Ok(());
        }
        "inherit" => {
            sink.set_inset_shadow_color(ShadowColor::Inherit);
            return Ok(());
        }
        "current" => {
            sink.set_inset_shadow_color(ShadowColor::Current);
            return Ok(());
        }
        _ => {}
    }
    if let Some((lhs, rhs)) = split_top_level_slash(rest) {
        if let Some(sh) = parse_inset_shadow_preset(lhs) {
            let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_inset_shadow(sh);
            sink.set_inset_shadow_alpha(a);
            return Ok(());
        }
        if let Some(inner) = lhs.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some(col_inner) = inner.strip_prefix("color:") {
                let c = parse_css_color_value(col_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.set_inset_shadow_color(ShadowColor::Color(c.with_opacity(a)));
                return Ok(());
            }
            if let Some((_, cs)) = parse_arbitrary_shadow(inner, true) {
                let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.set_inset_shadow_custom(cs);
                sink.set_inset_shadow_alpha(a);
                return Ok(());
            }
        }
    }
    if let Some(sh) = parse_inset_shadow_preset(rest) {
        sink.set_inset_shadow(sh);
        return Ok(());
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(col_inner) = inner.strip_prefix("color:") {
            let c =
                parse_css_color_value(col_inner).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_inset_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some(c) = parse_css_color_value(inner) {
            sink.set_inset_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some((_, cs)) = parse_arbitrary_shadow(inner, true) {
            sink.set_inset_shadow_custom(cs);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(c) = parse_color_token(rest) {
        sink.set_inset_shadow_color(ShadowColor::Color(c));
        return Ok(());
    }
    Err(ParseError::unknown(raw_token))
}

fn apply_inset_ring_rest<T: StyleSink>(
    sink: &mut T,
    rest: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    match rest {
        "inherit" => {
            sink.set_inset_ring_color(ShadowColor::Inherit);
            return Ok(());
        }
        "current" => {
            sink.set_inset_ring_color(ShadowColor::Current);
            return Ok(());
        }
        _ => {}
    }
    if let Some(w) = parse_ring_width(rest) {
        sink.set_inset_ring_width(w);
        return Ok(());
    }
    if let Some(c) = parse_color_token(rest) {
        sink.set_inset_ring_color(ShadowColor::Color(c));
        return Ok(());
    }
    Err(ParseError::unknown(raw_token))
}

fn apply_text_shadow_rest<T: StyleSink>(
    sink: &mut T,
    rest: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    match rest {
        "initial" => {
            sink.set_text_shadow_color(ShadowColor::Initial);
            return Ok(());
        }
        "inherit" => {
            sink.set_text_shadow_color(ShadowColor::Inherit);
            return Ok(());
        }
        "current" => {
            sink.set_text_shadow_color(ShadowColor::Current);
            return Ok(());
        }
        _ => {}
    }
    if let Some((lhs, rhs)) = split_top_level_slash(rest) {
        if let Some(sh) = parse_text_shadow_preset(lhs) {
            let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_text_shadow(sh);
            sink.set_text_shadow_alpha(a);
            return Ok(());
        }
        if let Some(inner) = lhs.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some(col_inner) = inner.strip_prefix("color:") {
                let c = parse_css_color_value(col_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.set_text_shadow_color(ShadowColor::Color(c.with_opacity(a)));
                return Ok(());
            }
            if let Some((_, cs)) = parse_arbitrary_shadow(inner, false) {
                let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.set_text_shadow_custom(cs);
                sink.set_text_shadow_alpha(a);
                return Ok(());
            }
        }
    }
    if let Some(sh) = parse_text_shadow_preset(rest) {
        sink.set_text_shadow(sh);
        return Ok(());
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(col_inner) = inner.strip_prefix("color:") {
            let c =
                parse_css_color_value(col_inner).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_text_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some(c) = parse_css_color_value(inner) {
            sink.set_text_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some((_, cs)) = parse_arbitrary_shadow(inner, false) {
            sink.set_text_shadow_custom(cs);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(c) = parse_color_token(rest) {
        sink.set_text_shadow_color(ShadowColor::Color(c));
        return Ok(());
    }
    Err(ParseError::unknown(raw_token))
}

fn apply_mask_stop<T: StyleSink>(
    sink: &mut T,
    mask: u8,
    is_to: bool,
    rest: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    if let Some(pct) = parse_grad_stop_pct(rest) {
        sink.set_mask_stop_pos(mask, is_to, false, pct);
        return Ok(());
    }
    if let Some(px) = parse_arbitrary_px(rest) {
        sink.set_mask_stop_pos(mask, is_to, true, px);
        return Ok(());
    }
    if let Some(rem) = parse_arbitrary_rem(rest) {
        sink.set_mask_stop_pos(mask, is_to, true, rem * 16.0);
        return Ok(());
    }
    if let Some(units) = parse_nonneg_decimal_token(rest) {
        sink.set_mask_stop_pos(mask, is_to, true, units * 4.0);
        return Ok(());
    }
    if let Some(color) = parse_color_token(rest) {
        sink.set_mask_stop_color(mask, is_to, color);
        return Ok(());
    }
    Err(ParseError::unknown(raw_token))
}

/// Parses Tailwind CSS v4 `aspect-*` values (`square`, `video`, `auto`, `<w>/<h>`, `[<value>]`).
fn parse_aspect_ratio(token: &str) -> Option<AspectRatio> {
    match token {
        "auto" => return Some(AspectRatio::Auto),
        "square" => return Some(AspectRatio::Ratio(1.0, 1.0)),
        "video" => return Some(AspectRatio::Ratio(16.0, 9.0)),
        _ => {}
    }

    let inner = token
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(token);
    let is_arbitrary = token.starts_with('[') && token.ends_with(']');

    if let Some((w_str, h_str)) = inner.split_once('/') {
        let w: f32 = w_str.trim().parse().ok()?;
        let h: f32 = h_str.trim().parse().ok()?;
        if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 {
            return Some(AspectRatio::Ratio(w, h));
        }
        return None;
    }

    if is_arbitrary {
        let v: f32 = inner.trim().parse().ok()?;
        if v.is_finite() && v > 0.0 {
            return Some(AspectRatio::Ratio(v, 1.0));
        }
    }

    None
}

/// Parses Tailwind CSS v4 `columns-*` values (`auto`, `<N>`, `3xs`..`7xl`, `[<value>]`).
fn parse_columns(token: &str) -> Option<Columns> {
    match token {
        "auto" => return Some(Columns::Auto),
        "3xs" => return Some(Columns::Width(256.0)),
        "2xs" => return Some(Columns::Width(288.0)),
        "xs" => return Some(Columns::Width(320.0)),
        "sm" => return Some(Columns::Width(384.0)),
        "md" => return Some(Columns::Width(448.0)),
        "lg" => return Some(Columns::Width(512.0)),
        "xl" => return Some(Columns::Width(576.0)),
        "2xl" => return Some(Columns::Width(672.0)),
        "3xl" => return Some(Columns::Width(768.0)),
        "4xl" => return Some(Columns::Width(896.0)),
        "5xl" => return Some(Columns::Width(1024.0)),
        "6xl" => return Some(Columns::Width(1152.0)),
        "7xl" => return Some(Columns::Width(1280.0)),
        _ => {}
    }

    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(px_str) = inner.strip_suffix("px") {
            let px: f32 = px_str.parse().ok()?;
            if px.is_finite() && px > 0.0 {
                return Some(Columns::Width(px));
            }
            return None;
        }
        if let Some(rem_str) = inner.strip_suffix("rem") {
            let rem: f32 = rem_str.parse().ok()?;
            if rem.is_finite() && rem > 0.0 {
                return Some(Columns::Width(rem * 16.0));
            }
            return None;
        }
        let n: u16 = inner.parse().ok()?;
        if n >= 1 {
            return Some(Columns::Count(n));
        }
        return None;
    }

    let n: u16 = token.parse().ok()?;
    if n >= 1 {
        Some(Columns::Count(n))
    } else {
        None
    }
}

fn parse_nonneg_number_or_arbitrary(token: &str) -> Option<f32> {
    let inner = token
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(token);
    let v: f32 = inner.parse().ok()?;
    if v.is_finite() && v >= 0.0 {
        Some(v)
    } else {
        None
    }
}

fn parse_positive_u16_or_arbitrary(token: &str) -> Option<u16> {
    let inner = token
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(token);
    let n: u16 = inner.parse().ok()?;
    if n >= 1 {
        Some(n)
    } else {
        None
    }
}

fn parse_order(token: &str, negated: bool) -> Option<i32> {
    let inner = token
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(token);
    let v: i32 = inner.parse().ok()?;
    Some(if negated { -v } else { v })
}

fn parse_signed_grid_line(token: &str, negated: bool) -> Option<GridLine> {
    if !negated && token == "auto" {
        return Some(GridLine::Auto);
    }
    let inner = token
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(token);
    let v: i16 = inner.parse().ok()?;
    if v == 0 {
        return None;
    }
    Some(GridLine::Line(if negated { -v } else { v }))
}

fn parse_grid_line_atom(atom: &str) -> Option<GridLine> {
    let trimmed = atom.trim();
    if trimmed == "auto" {
        return Some(GridLine::Auto);
    }
    if let Some(rest) = trimmed.strip_prefix("span") {
        let rest = rest.trim();
        let n: u16 = rest.parse().ok()?;
        if n >= 1 {
            return Some(GridLine::Span(n));
        }
        return None;
    }
    let n: i16 = trimmed.parse().ok()?;
    if n != 0 {
        Some(GridLine::Line(n))
    } else {
        None
    }
}

fn parse_grid_line_pair(inner: &str) -> Option<(Option<GridLine>, Option<GridLine>)> {
    let normalized = inner.replace('_', " ");
    let trimmed = normalized.trim();
    if trimmed == "auto" {
        return Some((Some(GridLine::Auto), Some(GridLine::Auto)));
    }
    if let Some((lhs, rhs)) = trimmed.split_once('/') {
        let s = parse_grid_line_atom(lhs)?;
        let e = parse_grid_line_atom(rhs)?;
        return Some((Some(s), Some(e)));
    }
    let single = parse_grid_line_atom(trimmed)?;
    match single {
        GridLine::Span(n) => Some((Some(GridLine::Span(n)), Some(GridLine::Span(n)))),
        other => Some((Some(other), None)),
    }
}

fn parse_flex_basis_arbitrary(inner: &str) -> Option<IssLength> {
    let s = inner.trim();
    if s == "auto" {
        return Some(IssLength::Auto);
    }
    if s == "0" {
        return Some(IssLength::Px(0.0));
    }
    if let Some(px_str) = s.strip_suffix("px") {
        let v: f32 = px_str.parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(IssLength::Px(v));
    }
    if let Some(rem_str) = s.strip_suffix("rem") {
        let v: f32 = rem_str.parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(IssLength::Px(v * 16.0));
    }
    if let Some(pct_str) = s.strip_suffix('%') {
        let v: f32 = pct_str.parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(IssLength::Percent(v));
    }
    None
}

/// Parses Tailwind CSS v4 `basis-*` values (`0..96`, `px`, `auto`, `full`, `<n>/<d>`, `3xs..7xl`, `[<len>]`).
fn parse_flex_basis(token: &str) -> Option<IssLength> {
    match token {
        "auto" => return Some(IssLength::Auto),
        "full" => return Some(IssLength::Full),
        "px" => return Some(IssLength::Px(1.0)),
        "3xs" => return Some(IssLength::Px(256.0)),
        "2xs" => return Some(IssLength::Px(288.0)),
        "xs" => return Some(IssLength::Px(320.0)),
        "sm" => return Some(IssLength::Px(384.0)),
        "md" => return Some(IssLength::Px(448.0)),
        "lg" => return Some(IssLength::Px(512.0)),
        "xl" => return Some(IssLength::Px(576.0)),
        "2xl" => return Some(IssLength::Px(672.0)),
        "3xl" => return Some(IssLength::Px(768.0)),
        "4xl" => return Some(IssLength::Px(896.0)),
        "5xl" => return Some(IssLength::Px(1024.0)),
        "6xl" => return Some(IssLength::Px(1152.0)),
        "7xl" => return Some(IssLength::Px(1280.0)),
        _ => {}
    }

    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        return parse_flex_basis_arbitrary(inner);
    }

    if let Some((n_str, d_str)) = token.split_once('/') {
        let n: u16 = n_str.parse().ok()?;
        let d: u16 = d_str.parse().ok()?;
        if n > 0 && d > 0 {
            return Some(IssLength::Fraction(n, d));
        }
        return None;
    }

    parse_spacing_value(token).map(IssLength::Px)
}

/// Parses Tailwind CSS v4 `flex-<n>`, `flex-<n>/<d>`, and `flex-[<value>]`.
fn parse_flex_shorthand(token: &str) -> Option<(f32, f32, IssLength)> {
    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let normalized = inner.replace('_', " ");
        let parts: Vec<&str> = normalized.split_whitespace().collect();
        return match parts.as_slice() {
            [one] => {
                if *one == "none" {
                    Some((0.0, 0.0, IssLength::Auto))
                } else if *one == "auto" {
                    Some((1.0, 1.0, IssLength::Auto))
                } else if *one == "initial" {
                    Some((0.0, 1.0, IssLength::Auto))
                } else if let Ok(n) = one.parse::<f32>() {
                    (n.is_finite() && n >= 0.0).then_some((n, 1.0, IssLength::Percent(0.0)))
                } else {
                    let b = parse_flex_basis_arbitrary(one)?;
                    Some((1.0, 1.0, b))
                }
            }
            [a, b] => {
                let g: f32 = a.parse().ok()?;
                if !g.is_finite() || g < 0.0 {
                    return None;
                }
                if let Ok(s) = b.parse::<f32>() {
                    if s.is_finite() && s >= 0.0 {
                        return Some((g, s, IssLength::Percent(0.0)));
                    }
                    return None;
                }
                let basis = parse_flex_basis_arbitrary(b)?;
                Some((g, 1.0, basis))
            }
            [a, b, c] => {
                let g: f32 = a.parse().ok()?;
                let s: f32 = b.parse().ok()?;
                if !g.is_finite() || g < 0.0 || !s.is_finite() || s < 0.0 {
                    return None;
                }
                let basis = parse_flex_basis_arbitrary(c)?;
                Some((g, s, basis))
            }
            _ => None,
        };
    }

    if let Some((n_str, d_str)) = token.split_once('/') {
        let n: u16 = n_str.parse().ok()?;
        let d: u16 = d_str.parse().ok()?;
        if n > 0 && d > 0 {
            return Some((1.0, 1.0, IssLength::Fraction(n, d)));
        }
        return None;
    }

    let n: f32 = token.parse().ok()?;
    if n.is_finite() && n >= 0.0 {
        Some((n, 1.0, IssLength::Percent(0.0)))
    } else {
        None
    }
}

fn parse_grid_track_bound(token: &str) -> Option<GridTrackBound> {
    let s = token.trim();
    match s {
        "auto" => return Some(GridTrackBound::Auto),
        "min-content" => return Some(GridTrackBound::MinContent),
        "max-content" => return Some(GridTrackBound::MaxContent),
        "0" => return Some(GridTrackBound::Px(0.0)),
        _ => {}
    }
    if let Some(px_str) = s.strip_suffix("px") {
        let v: f32 = px_str.parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(GridTrackBound::Px(v));
    }
    if let Some(rem_str) = s.strip_suffix("rem") {
        let v: f32 = rem_str.parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(GridTrackBound::Px(v * 16.0));
    }
    if let Some(pct_str) = s.strip_suffix('%') {
        let v: f32 = pct_str.parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(GridTrackBound::Percent(v));
    }
    if let Some(fr_str) = s.strip_suffix("fr") {
        let v: f32 = fr_str.parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(GridTrackBound::Fr(v));
    }
    None
}

fn parse_grid_track(token: &str) -> Option<GridTrack> {
    let s = token.trim();
    if let Some(inner) = s.strip_prefix("minmax(").and_then(|r| r.strip_suffix(')')) {
        let (a, b) = inner.split_once(',')?;
        let min_b = parse_grid_track_bound(a)?;
        let max_b = parse_grid_track_bound(b)?;
        return Some(GridTrack::MinMax(min_b, max_b));
    }
    match parse_grid_track_bound(s)? {
        GridTrackBound::Auto => Some(GridTrack::Auto),
        GridTrackBound::MinContent => Some(GridTrack::MinContent),
        GridTrackBound::MaxContent => Some(GridTrack::MaxContent),
        GridTrackBound::Px(v) => Some(GridTrack::Px(v)),
        GridTrackBound::Percent(p) => Some(GridTrack::Percent(p)),
        GridTrackBound::Fr(f) => Some(GridTrack::Fr(f)),
    }
}

/// Splits an arbitrary grid track list on top-level `_` or whitespace while keeping `(...)` intact.
fn split_top_level_tracks(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth: usize = 0;
    let mut start: Option<usize> = None;

    for (idx, ch) in s.char_indices() {
        match ch {
            '(' => {
                if start.is_none() {
                    start = Some(idx);
                }
                depth += 1;
            }
            ')' => {
                depth = depth.saturating_sub(1);
            }
            '_' | ' ' | '\t' if depth == 0 => {
                if let Some(st) = start.take() {
                    let piece = s[st..idx].trim();
                    if !piece.is_empty() {
                        parts.push(piece);
                    }
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(idx);
                }
            }
        }
    }
    if let Some(st) = start {
        let piece = s[st..].trim();
        if !piece.is_empty() {
            parts.push(piece);
        }
    }
    parts
}

fn parse_grid_template(token: &str) -> Option<GridTemplate> {
    match token {
        "none" => return Some(GridTemplate::None),
        "subgrid" => return Some(GridTemplate::Subgrid),
        _ => {}
    }
    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let mut out = [GridTrack::Auto; MAX_GRID_TRACKS];
        let mut len: usize = 0;
        for part in split_top_level_tracks(inner) {
            if let Some(rep_inner) = part
                .strip_prefix("repeat(")
                .and_then(|r| r.strip_suffix(')'))
            {
                let (count_str, track_str) = rep_inner.split_once(',')?;
                let count: usize = count_str.trim().parse().ok()?;
                if count == 0 {
                    return None;
                }
                let cleaned = track_str.replace('_', " ");
                let sub_parts = split_top_level_tracks(&cleaned);
                if sub_parts.is_empty() {
                    return None;
                }
                let mut parsed_sub = Vec::with_capacity(sub_parts.len());
                for sp in sub_parts {
                    parsed_sub.push(parse_grid_track(sp)?);
                }
                for _ in 0..count {
                    for &tr in &parsed_sub {
                        if len >= MAX_GRID_TRACKS {
                            return None;
                        }
                        out[len] = tr;
                        len += 1;
                    }
                }
            } else {
                if len >= MAX_GRID_TRACKS {
                    return None;
                }
                let cleaned = part.replace('_', " ");
                out[len] = parse_grid_track(&cleaned)?;
                len += 1;
            }
        }
        if len == 0 {
            return None;
        }
        return Some(GridTemplate::from_tracks(&out[..len]));
    }

    let n: u8 = token.parse().ok()?;
    if (1..=12).contains(&n) {
        Some(GridTemplate::RepeatEqual(n))
    } else {
        None
    }
}

// ============================================================================
// Section 9: Filters & Backdrop Filters (#120..#139)
// ============================================================================

fn parse_blur_radius(rest: &str) -> Option<f32> {
    match rest {
        "xs" => return Some(4.0),
        "sm" => return Some(8.0),
        "md" => return Some(12.0),
        "lg" => return Some(16.0),
        "xl" => return Some(24.0),
        "2xl" => return Some(40.0),
        "3xl" => return Some(64.0),
        "0" => return Some(0.0),
        _ => {}
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        return parse_css_nonneg_px(inner);
    }
    None
}

fn parse_css_nonneg_px(s: &str) -> Option<f32> {
    let s = s.trim();
    if s == "0" {
        return Some(0.0);
    }
    if let Some(px_str) = s.strip_suffix("px") {
        let v: f32 = px_str.trim().parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(v);
    }
    if let Some(rem_str) = s.strip_suffix("rem") {
        let v: f32 = rem_str.trim().parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(v * 16.0);
    }
    if let Some(em_str) = s.strip_suffix("em") {
        let v: f32 = em_str.trim().parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(v * 16.0);
    }
    None
}

fn parse_filter_factor_token(rest: &str, clamp_unit: bool) -> Option<f32> {
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let s = inner.trim();
        let val = if let Some(pct_str) = s.strip_suffix('%') {
            let v: f32 = pct_str.trim().parse().ok()?;
            v / 100.0
        } else {
            s.parse::<f32>().ok()?
        };
        if !val.is_finite() || val < 0.0 {
            return None;
        }
        return Some(if clamp_unit { val.clamp(0.0, 1.0) } else { val });
    }
    let n: f32 = rest.parse().ok()?;
    if !n.is_finite() || n < 0.0 {
        return None;
    }
    let val = n / 100.0;
    Some(if clamp_unit { val.clamp(0.0, 1.0) } else { val })
}

fn parse_filter_angle_deg(s: &str) -> Option<f32> {
    let s = s.trim();
    if s == "0" {
        return Some(0.0);
    }
    if let Some(deg_str) = s.strip_suffix("deg") {
        let v: f32 = deg_str.trim().parse().ok()?;
        return v.is_finite().then_some(v);
    }
    if let Some(turn_str) = s.strip_suffix("turn") {
        let v: f32 = turn_str.trim().parse().ok()?;
        return v.is_finite().then_some(v * 360.0);
    }
    if let Some(grad_str) = s.strip_suffix("grad") {
        let v: f32 = grad_str.trim().parse().ok()?;
        return v.is_finite().then_some(v * 0.9);
    }
    if let Some(rad_str) = s.strip_suffix("rad") {
        let v: f32 = rad_str.trim().parse().ok()?;
        return v.is_finite().then_some(v.to_degrees());
    }
    None
}

fn parse_hue_rotate_token(rest: &str, neg: bool) -> Option<f32> {
    let deg = if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        parse_filter_angle_deg(inner)?
    } else {
        let v: f32 = rest.parse().ok()?;
        if !v.is_finite() || v < 0.0 {
            return None;
        }
        v
    };
    Some(if neg { -deg } else { deg })
}

fn parse_drop_shadow_preset(s: &str) -> Option<DropShadowPreset> {
    match s {
        "none" => Some(DropShadowPreset::None),
        "xs" => Some(DropShadowPreset::Xs),
        "sm" => Some(DropShadowPreset::Sm),
        "md" => Some(DropShadowPreset::Md),
        "lg" => Some(DropShadowPreset::Lg),
        "xl" => Some(DropShadowPreset::Xl),
        "2xl" => Some(DropShadowPreset::TwoXl),
        _ => None,
    }
}

fn apply_drop_shadow_rest<T: StyleSink>(
    sink: &mut T,
    rest: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    match rest {
        "initial" => {
            sink.set_filter_drop_shadow_color(ShadowColor::Initial);
            return Ok(());
        }
        "inherit" => {
            sink.set_filter_drop_shadow_color(ShadowColor::Inherit);
            return Ok(());
        }
        "current" => {
            sink.set_filter_drop_shadow_color(ShadowColor::Current);
            return Ok(());
        }
        "transparent" => {
            sink.set_filter_drop_shadow_color(ShadowColor::Color(IssColor::TRANSPARENT));
            return Ok(());
        }
        _ => {}
    }
    if let Some((lhs, rhs)) = split_top_level_slash(rest) {
        if let Some(ds) = parse_drop_shadow_preset(lhs) {
            let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_filter_drop_shadow(ds);
            sink.set_filter_drop_shadow_alpha(a);
            return Ok(());
        }
        if let Some(inner) = lhs.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some(col_inner) = inner.strip_prefix("color:") {
                let c = parse_css_color_value(col_inner)
                    .ok_or_else(|| ParseError::unknown(raw_token))?;
                let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.set_filter_drop_shadow_color(ShadowColor::Color(c.with_opacity(a)));
                return Ok(());
            }
            if let Some((_, cs)) = parse_arbitrary_shadow(inner, false) {
                let a = parse_alpha_modifier(rhs).ok_or_else(|| ParseError::unknown(raw_token))?;
                sink.set_filter_drop_shadow_custom(cs);
                sink.set_filter_drop_shadow_alpha(a);
                return Ok(());
            }
        }
    }
    if let Some(ds) = parse_drop_shadow_preset(rest) {
        sink.set_filter_drop_shadow(ds);
        return Ok(());
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Some(col_inner) = inner.strip_prefix("color:") {
            let c =
                parse_css_color_value(col_inner).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.set_filter_drop_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some(c) = parse_css_color_value(inner) {
            sink.set_filter_drop_shadow_color(ShadowColor::Color(c));
            return Ok(());
        }
        if let Some((_, cs)) = parse_arbitrary_shadow(inner, false) {
            sink.set_filter_drop_shadow_custom(cs);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(c) = parse_color_token(rest) {
        sink.set_filter_drop_shadow_color(ShadowColor::Color(c));
        return Ok(());
    }
    Err(ParseError::unknown(raw_token))
}

fn parse_css_filter_arg_factor(arg: &str, clamp_unit: bool) -> Option<f32> {
    let s = arg.trim();
    let v = if let Some(pct) = s.strip_suffix('%') {
        pct.trim().parse::<f32>().ok()? / 100.0
    } else {
        s.parse::<f32>().ok()?
    };
    if !v.is_finite() || v < 0.0 {
        return None;
    }
    Some(if clamp_unit { v.clamp(0.0, 1.0) } else { v })
}

fn try_parse_arbitrary_filter_ops(inner: &str, is_backdrop: bool) -> Option<Vec<StyleOp>> {
    let trimmed = inner.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed == "none" {
        return Some(vec![if is_backdrop {
            StyleOp::BackdropFilterNone
        } else {
            StyleOp::FilterNone
        }]);
    }
    let parts = split_top_level_tracks(trimmed);
    if parts.is_empty() {
        return None;
    }
    let mut ops = Vec::with_capacity(parts.len());
    for part in parts {
        let lp = part.find('(')?;
        if !part.ends_with(')') {
            return None;
        }
        let name = part[..lp].trim();
        let arg = &part[lp + 1..part.len() - 1];
        match name {
            "blur" => {
                let px = parse_css_nonneg_px(arg)?;
                ops.push(if is_backdrop {
                    StyleOp::BackdropBlur(px)
                } else {
                    StyleOp::FilterBlur(px)
                });
            }
            "brightness" => {
                let f = parse_css_filter_arg_factor(arg, false)?;
                ops.push(if is_backdrop {
                    StyleOp::BackdropBrightness(f)
                } else {
                    StyleOp::FilterBrightness(f)
                });
            }
            "contrast" => {
                let f = parse_css_filter_arg_factor(arg, false)?;
                ops.push(if is_backdrop {
                    StyleOp::BackdropContrast(f)
                } else {
                    StyleOp::FilterContrast(f)
                });
            }
            "grayscale" => {
                let f = if arg.trim().is_empty() {
                    1.0
                } else {
                    parse_css_filter_arg_factor(arg, true)?
                };
                ops.push(if is_backdrop {
                    StyleOp::BackdropGrayscale(f)
                } else {
                    StyleOp::FilterGrayscale(f)
                });
            }
            "hue-rotate" => {
                let deg = parse_filter_angle_deg(arg)?;
                ops.push(if is_backdrop {
                    StyleOp::BackdropHueRotate(deg)
                } else {
                    StyleOp::FilterHueRotate(deg)
                });
            }
            "invert" => {
                let f = if arg.trim().is_empty() {
                    1.0
                } else {
                    parse_css_filter_arg_factor(arg, true)?
                };
                ops.push(if is_backdrop {
                    StyleOp::BackdropInvert(f)
                } else {
                    StyleOp::FilterInvert(f)
                });
            }
            "opacity" if is_backdrop => {
                let f = parse_css_filter_arg_factor(arg, true)?;
                ops.push(StyleOp::BackdropOpacity(f));
            }
            "saturate" => {
                let f = parse_css_filter_arg_factor(arg, false)?;
                ops.push(if is_backdrop {
                    StyleOp::BackdropSaturate(f)
                } else {
                    StyleOp::FilterSaturate(f)
                });
            }
            "sepia" => {
                let f = if arg.trim().is_empty() {
                    1.0
                } else {
                    parse_css_filter_arg_factor(arg, true)?
                };
                ops.push(if is_backdrop {
                    StyleOp::BackdropSepia(f)
                } else {
                    StyleOp::FilterSepia(f)
                });
            }
            "drop-shadow" if !is_backdrop => {
                let (_, cs) = parse_arbitrary_shadow(arg, false)?;
                ops.push(StyleOp::FilterDropShadowCustom(cs));
            }
            _ => return None,
        }
    }
    Some(ops)
}

fn try_apply_filter_token<T: StyleSink>(
    sink: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    let (neg, body) = match token.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, token),
    };

    // Negative angles: `-hue-rotate-*` and `-backdrop-hue-rotate-*`
    if let Some(rest) = body.strip_prefix("hue-rotate-") {
        let deg = parse_hue_rotate_token(rest, neg).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_hue_rotate(deg);
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("backdrop-hue-rotate-") {
        let deg = parse_hue_rotate_token(rest, neg).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_hue_rotate(deg);
        return Ok(true);
    }
    if neg {
        return Ok(false);
    }

    // Bare keywords (#120, #121, #124, #125, #127, #129, #130, #131, #134, #136, #139)
    match token {
        "filter" => return Ok(true),
        "filter-none" => {
            sink.set_filter_none();
            return Ok(true);
        }
        "blur" => {
            sink.set_filter_blur(8.0);
            return Ok(true);
        }
        "blur-none" => {
            sink.set_filter_blur_none();
            return Ok(true);
        }
        "drop-shadow" => {
            sink.set_filter_drop_shadow(DropShadowPreset::Sm);
            return Ok(true);
        }
        "grayscale" => {
            sink.set_filter_grayscale(1.0);
            return Ok(true);
        }
        "invert" => {
            sink.set_filter_invert(1.0);
            return Ok(true);
        }
        "sepia" => {
            sink.set_filter_sepia(1.0);
            return Ok(true);
        }
        "backdrop-filter" => return Ok(true),
        "backdrop-filter-none" => {
            sink.set_backdrop_filter_none();
            return Ok(true);
        }
        "backdrop-blur" => {
            sink.set_backdrop_blur(8.0);
            return Ok(true);
        }
        "backdrop-blur-none" => {
            sink.set_backdrop_blur_none();
            return Ok(true);
        }
        "backdrop-grayscale" => {
            sink.set_backdrop_grayscale(1.0);
            return Ok(true);
        }
        "backdrop-invert" => {
            sink.set_backdrop_invert(1.0);
            return Ok(true);
        }
        "backdrop-sepia" => {
            sink.set_backdrop_sepia(1.0);
            return Ok(true);
        }
        _ => {}
    }

    // Arbitrary `filter-[...]` (#120)
    if let Some(inner) = token
        .strip_prefix("filter-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        if inner.trim().is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        if let Some(ops) = try_parse_arbitrary_filter_ops(inner, false) {
            if ops.as_slice() != [StyleOp::FilterNone] {
                sink.push_op(StyleOp::FilterNone);
            }
            for op in ops {
                sink.push_op(op);
            }
        } else {
            let normalized = inner.replace('_', " ");
            sink.set_text_str(TextStrSlot::FilterCustom, normalized.trim());
        }
        return Ok(true);
    }

    // Element filters (#121..#129)
    if let Some(rest) = token.strip_prefix("blur-") {
        let px = parse_blur_radius(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_blur(px);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("brightness-") {
        let f = parse_filter_factor_token(rest, false)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_brightness(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("contrast-") {
        let f = parse_filter_factor_token(rest, false)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_contrast(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("drop-shadow-") {
        apply_drop_shadow_rest(sink, rest, raw_token)?;
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("grayscale-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_grayscale(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("invert-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_invert(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("saturate-") {
        let f = parse_filter_factor_token(rest, false)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_saturate(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("sepia-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_filter_sepia(f);
        return Ok(true);
    }

    // Backdrop filters (#130..#139)
    if let Some(inner) = token
        .strip_prefix("backdrop-filter-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        if inner.trim().is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        if let Some(ops) = try_parse_arbitrary_filter_ops(inner, true) {
            if ops.as_slice() != [StyleOp::BackdropFilterNone] {
                sink.push_op(StyleOp::BackdropFilterNone);
            }
            for op in ops {
                sink.push_op(op);
            }
        } else {
            let normalized = inner.replace('_', " ");
            sink.set_text_str(TextStrSlot::BackdropFilterCustom, normalized.trim());
        }
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-blur-") {
        let px = parse_blur_radius(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_blur(px);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-brightness-") {
        let f = parse_filter_factor_token(rest, false)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_brightness(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-contrast-") {
        let f = parse_filter_factor_token(rest, false)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_contrast(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-grayscale-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_grayscale(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-invert-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_invert(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-opacity-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_opacity(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-saturate-") {
        let f = parse_filter_factor_token(rest, false)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_saturate(f);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("backdrop-sepia-") {
        let f = parse_filter_factor_token(rest, true)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.set_backdrop_sepia(f);
        return Ok(true);
    }

    Ok(false)
}

// ============================================================================
// Section 10 Tables (#140..#143) & Section 12 Transforms + Zoom (#150..#160)
// ============================================================================

fn parse_nonneg_spacing_or_arbitrary_px(rest: &str) -> Option<f32> {
    if rest == "px" {
        return Some(1.0);
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        return parse_css_nonneg_px(inner);
    }
    parse_nonneg_decimal_token(rest).map(|u| u * 4.0)
}

fn parse_origin_preset(rest: &str) -> Option<BgPositionPreset> {
    match rest {
        "center" => Some(BgPositionPreset::Center),
        "top" => Some(BgPositionPreset::Top),
        "top-right" => Some(BgPositionPreset::TopRight),
        "right" => Some(BgPositionPreset::Right),
        "bottom-right" => Some(BgPositionPreset::BottomRight),
        "bottom" => Some(BgPositionPreset::Bottom),
        "bottom-left" => Some(BgPositionPreset::BottomLeft),
        "left" => Some(BgPositionPreset::Left),
        "top-left" => Some(BgPositionPreset::TopLeft),
        _ => None,
    }
}

fn parse_origin_arbitrary(inner: &str) -> Option<(BgCoord, BgCoord, Option<f32>)> {
    let normalized = inner.replace('_', " ");
    let parts: Vec<&str> = normalized.split_whitespace().collect();
    match parts.len() {
        1 | 2 => {
            let (x, y) = parse_bg_coord_pair(&parts)?;
            Some((x, y, None))
        }
        3 => {
            let (x, y) = parse_bg_coord_pair(&parts[..2])?;
            let z = parse_signed_css_px(parts[2])?;
            Some((x, y, Some(z)))
        }
        _ => None,
    }
}

fn parse_transform_angle_deg(rest: &str, neg: bool) -> Option<f32> {
    let deg = if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        eval_css_calc(inner, CalcUnit::Deg).or_else(|| parse_filter_angle_deg(inner))?
    } else {
        let v: f32 = rest.parse().ok()?;
        if !v.is_finite() || v < 0.0 {
            return None;
        }
        v
    };
    Some(if neg { -deg } else { deg })
}

fn parse_scale_factor_token(rest: &str, neg: bool) -> Option<f32> {
    let f = if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let s = inner.trim();
        let v = if let Some(pct) = s.strip_suffix('%') {
            pct.trim().parse::<f32>().ok()? / 100.0
        } else {
            s.parse::<f32>().ok()?
        };
        if !v.is_finite() {
            return None;
        }
        v
    } else {
        let v: f32 = rest.parse().ok()?;
        if !v.is_finite() || v < 0.0 {
            return None;
        }
        v / 100.0
    };
    Some(if neg { -f } else { f })
}

fn parse_translate_coord(rest: &str, neg: bool) -> Option<BgCoord> {
    if rest == "full" {
        return Some(BgCoord::Percent(if neg { -100.0 } else { 100.0 }));
    }
    if rest == "px" {
        return Some(BgCoord::Px(if neg { -1.0 } else { 1.0 }));
    }
    if let Some((num_s, den_s)) = rest.split_once('/') {
        if !rest.starts_with('[') {
            let n: f32 = num_s.parse().ok()?;
            let d: f32 = den_s.parse().ok()?;
            if n.is_finite() && d.is_finite() && d > 0.0 {
                let pct = (n / d) * 100.0;
                return Some(BgCoord::Percent(if neg { -pct } else { pct }));
            }
            return None;
        }
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let s = inner.trim();
        if let Some(p) = eval_css_calc(s, CalcUnit::Percent) {
            return Some(BgCoord::Percent(if neg { -p } else { p }));
        }
        if let Some(pct_s) = s.strip_suffix('%') {
            let p: f32 = pct_s.trim().parse().ok()?;
            if p.is_finite() {
                return Some(BgCoord::Percent(if neg { -p } else { p }));
            }
            return None;
        }
        let px = parse_signed_css_px(s)?;
        return Some(BgCoord::Px(if neg { -px } else { px }));
    }
    let u = parse_nonneg_decimal_token(rest)?;
    let px = u * 4.0;
    Some(BgCoord::Px(if neg { -px } else { px }))
}

fn parse_translate_z_px(rest: &str, neg: bool) -> Option<f32> {
    if rest == "px" {
        return Some(if neg { -1.0 } else { 1.0 });
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let px = parse_signed_css_px(inner.trim())?;
        return Some(if neg { -px } else { px });
    }
    let u = parse_nonneg_decimal_token(rest)?;
    let px = u * 4.0;
    Some(if neg { -px } else { px })
}

fn parse_perspective_px(rest: &str) -> Option<f32> {
    match rest {
        "dramatic" => Some(100.0),
        "near" => Some(300.0),
        "normal" => Some(500.0),
        "midrange" => Some(800.0),
        "distant" => Some(1200.0),
        _ => {
            let inner = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']'))?;
            parse_css_nonneg_px(inner)
        }
    }
}

fn parse_zoom_token(rest: &str) -> Option<Option<f32>> {
    if rest == "normal" {
        return Some(None);
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let s = inner.trim();
        if s == "normal" {
            return Some(None);
        }
        let v = if let Some(pct) = s.strip_suffix('%') {
            pct.trim().parse::<f32>().ok()? / 100.0
        } else {
            s.parse::<f32>().ok()?
        };
        if v.is_finite() && v >= 0.0 {
            return Some(Some(v));
        }
        return None;
    }
    let v: f32 = rest.parse().ok()?;
    if v.is_finite() && v >= 0.0 {
        Some(Some(v / 100.0))
    } else {
        None
    }
}

fn try_apply_table_transform_token<T: StyleSink>(
    sink: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    let (neg, body) = match token.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, token),
    };

    // Signed transforms: rotate / rotate-x/y/z / scale / scale-x/y/z / skew / skew-x/y / translate / translate-x/y/z
    if let Some(rest) = body.strip_prefix("rotate-x-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::RotateX(deg));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("rotate-y-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::RotateY(deg));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("rotate-z-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::RotateZ(deg));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("rotate-") {
        if !neg && rest == "none" {
            sink.push_op(StyleOp::RotateNone);
            return Ok(true);
        }
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::Rotate(deg));
        return Ok(true);
    }

    if let Some(rest) = body.strip_prefix("scale-x-") {
        let f = parse_scale_factor_token(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::ScaleX(f));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("scale-y-") {
        let f = parse_scale_factor_token(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::ScaleY(f));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("scale-z-") {
        let f = parse_scale_factor_token(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::ScaleZ(f));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("scale-") {
        if !neg && rest == "none" {
            sink.push_op(StyleOp::ScaleNone);
            return Ok(true);
        }
        if !neg && rest == "3d" {
            sink.push_op(StyleOp::Scale3d);
            return Ok(true);
        }
        let f = parse_scale_factor_token(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::Scale(f));
        return Ok(true);
    }

    if let Some(rest) = body.strip_prefix("skew-x-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::SkewX(deg));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("skew-y-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::SkewY(deg));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("skew-") {
        let deg = parse_transform_angle_deg(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::Skew(deg));
        return Ok(true);
    }

    if let Some(rest) = body.strip_prefix("translate-x-") {
        let c = parse_translate_coord(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::TranslateX(c));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("translate-y-") {
        let c = parse_translate_coord(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::TranslateY(c));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("translate-z-") {
        let px = parse_translate_z_px(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::TranslateZ(px));
        return Ok(true);
    }
    if let Some(rest) = body.strip_prefix("translate-") {
        if !neg && rest == "none" {
            sink.push_op(StyleOp::TranslateNone);
            return Ok(true);
        }
        if !neg && rest == "3d" {
            sink.push_op(StyleOp::Translate3d);
            return Ok(true);
        }
        let c = parse_translate_coord(rest, neg)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::Translate(c));
        return Ok(true);
    }

    if neg {
        return Ok(false);
    }

    // Standalone Table & Transform keywords
    match token {
        // Section 10: Tables (#140..#143)
        "border-collapse" => {
            sink.push_op(StyleOp::BorderCollapse(BorderCollapse::Collapse));
            return Ok(true);
        }
        "border-separate" => {
            sink.push_op(StyleOp::BorderCollapse(BorderCollapse::Separate));
            return Ok(true);
        }
        "table-auto" => {
            sink.push_op(StyleOp::TableLayout(TableLayout::Auto));
            return Ok(true);
        }
        "table-fixed" => {
            sink.push_op(StyleOp::TableLayout(TableLayout::Fixed));
            return Ok(true);
        }
        "caption-top" => {
            sink.push_op(StyleOp::CaptionSide(CaptionSide::Top));
            return Ok(true);
        }
        "caption-bottom" => {
            sink.push_op(StyleOp::CaptionSide(CaptionSide::Bottom));
            return Ok(true);
        }
        // Section 12: Transforms (#150, #151, #156, #158)
        "backface-visible" => {
            sink.push_op(StyleOp::BackfaceVisibility(BackfaceVisibility::Visible));
            return Ok(true);
        }
        "backface-hidden" => {
            sink.push_op(StyleOp::BackfaceVisibility(BackfaceVisibility::Hidden));
            return Ok(true);
        }
        "perspective-none" => {
            sink.push_op(StyleOp::PerspectiveNone);
            return Ok(true);
        }
        "transform" => return Ok(true),
        "transform-none" => {
            sink.push_op(StyleOp::TransformNone);
            return Ok(true);
        }
        "transform-gpu" => {
            sink.push_op(StyleOp::TransformGpu);
            return Ok(true);
        }
        "transform-cpu" => {
            sink.push_op(StyleOp::TransformCpu);
            return Ok(true);
        }
        "transform-3d" => {
            sink.push_op(StyleOp::TransformStyle(TransformStyle::Preserve3d));
            return Ok(true);
        }
        "transform-flat" => {
            sink.push_op(StyleOp::TransformStyle(TransformStyle::Flat));
            return Ok(true);
        }
        _ => {}
    }

    // Section 10: border-spacing-* (#141)
    if let Some(rest) = token.strip_prefix("border-spacing-x-") {
        let px = parse_nonneg_spacing_or_arbitrary_px(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::BorderSpacingX(px));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("border-spacing-y-") {
        let px = parse_nonneg_spacing_or_arbitrary_px(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::BorderSpacingY(px));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("border-spacing-") {
        let px = parse_nonneg_spacing_or_arbitrary_px(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::BorderSpacing(px));
        return Ok(true);
    }

    // Section 12: perspective-origin-* (#152) MUST be before `perspective-*`
    if let Some(rest) = token.strip_prefix("perspective-origin-") {
        if let Some(p) = parse_origin_preset(rest) {
            sink.push_op(StyleOp::PerspectiveOriginPreset(p));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let (x, y) = parse_bg_position_arbitrary(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_op(StyleOp::PerspectiveOriginX(x));
            sink.push_op(StyleOp::PerspectiveOriginY(y));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Section 12: perspective-* (#151)
    if let Some(rest) = token.strip_prefix("perspective-") {
        let px = parse_perspective_px(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::Perspective(px));
        return Ok(true);
    }

    // Section 12: origin-* (#157)
    if let Some(rest) = token.strip_prefix("origin-") {
        if let Some(p) = parse_origin_preset(rest) {
            sink.push_op(StyleOp::TransformOriginPreset(p));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let (x, y, z) = parse_origin_arbitrary(inner)
                .ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_op(StyleOp::TransformOriginX(x));
            sink.push_op(StyleOp::TransformOriginY(y));
            if let Some(zv) = z {
                sink.push_op(StyleOp::TransformOriginZ(zv));
            } else {
                sink.push_op(StyleOp::TransformOriginClearZ);
            }
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Section 12: arbitrary transform-[...] (#156)
    if let Some(inner) = token
        .strip_prefix("transform-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let normalized = inner.replace('_', " ");
        let trimmed = normalized.trim();
        if trimmed.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        if trimmed == "none" {
            sink.push_op(StyleOp::TransformNone);
        } else {
            sink.set_text_str(TextStrSlot::TransformCustom, trimmed);
        }
        return Ok(true);
    }

    // Section 12: zoom-* (#160)
    if let Some(rest) = token.strip_prefix("zoom-") {
        match parse_zoom_token(rest).ok_or_else(|| ParseError::unknown(raw_token))? {
            None => sink.push_op(StyleOp::ZoomNormal),
            Some(f) => sink.push_op(StyleOp::Zoom(f)),
        }
        return Ok(true);
    }

    Ok(false)
}

fn parse_css_time_ms(s: &str, allow_negative: bool) -> Option<f32> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let val = if let Some(ms_str) = trimmed.strip_suffix("ms") {
        ms_str.trim().parse::<f32>().ok()?
    } else {
        let s_str = trimmed.strip_suffix('s')?;
        s_str.trim().parse::<f32>().ok()? * 1000.0
    };
    if !val.is_finite() {
        return None;
    }
    if !allow_negative && val < 0.0 {
        return None;
    }
    Some(val)
}

fn parse_cubic_bezier_args(inner: &str) -> Option<[f32; 4]> {
    let body = inner
        .strip_prefix("cubic-bezier(")
        .and_then(|s| s.strip_suffix(')'))?;
    let mut vals = [0.0f32; 4];
    let mut count = 0usize;
    for part in body.split(',') {
        if count >= 4 {
            return None;
        }
        let v: f32 = part.trim().parse().ok()?;
        if !v.is_finite() {
            return None;
        }
        vals[count] = v;
        count += 1;
    }
    if count != 4 {
        return None;
    }
    if !(0.0..=1.0).contains(&vals[0]) || !(0.0..=1.0).contains(&vals[2]) {
        return None;
    }
    Some(vals)
}

fn parse_steps_args(inner: &str) -> Option<(u16, StepPosition)> {
    let body = inner.strip_prefix("steps(").and_then(|s| s.strip_suffix(')'))?;
    let mut parts = body.split(',');
    let n_str = parts.next()?.trim();
    let count: u16 = n_str.parse().ok()?;
    if count == 0 {
        return None;
    }
    let pos = match parts.next().map(str::trim) {
        None | Some("end" | "jump-end") => StepPosition::JumpEnd,
        Some("start" | "jump-start") => StepPosition::JumpStart,
        Some("jump-none") => {
            if count < 2 {
                return None;
            }
            StepPosition::JumpNone
        }
        Some("jump-both") => StepPosition::JumpBoth,
        _ => return None,
    };
    if parts.next().is_some() {
        return None;
    }
    Some((count, pos))
}

fn parse_svg_paint_rest(rest: &str) -> Option<SvgPaint> {
    match rest {
        "none" => return Some(SvgPaint::None),
        "inherit" => return Some(SvgPaint::Inherit),
        "current" => return Some(SvgPaint::Current),
        "transparent" => return Some(SvgPaint::Color(IssColor::TRANSPARENT)),
        _ => {}
    }
    if let Some(c) = parse_color_token(rest) {
        return Some(SvgPaint::Color(c));
    }
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let norm = inner.replace('_', " ");
        let t = norm.trim();
        let t = t.strip_prefix("color:").map(str::trim).unwrap_or(t);
        match t {
            "none" => return Some(SvgPaint::None),
            "inherit" => return Some(SvgPaint::Inherit),
            "currentColor" | "currentcolor" => return Some(SvgPaint::Current),
            "transparent" => return Some(SvgPaint::Color(IssColor::TRANSPARENT)),
            _ => {}
        }
        if let Some(c) = parse_css_color_value(t) {
            return Some(SvgPaint::Color(c));
        }
    }
    None
}

fn parse_stroke_width_rest(rest: &str) -> Option<(f32, bool)> {
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let t = inner.trim();
        let t = t.strip_prefix("length:").map(str::trim).unwrap_or(t);
        if let Some(px_s) = t.strip_suffix("px") {
            let v: f32 = px_s.trim().parse().ok()?;
            return (v.is_finite() && v >= 0.0).then_some((v, true));
        }
        if let Some(rem_s) = t.strip_suffix("rem") {
            let v: f32 = rem_s.trim().parse().ok()?;
            return (v.is_finite() && v >= 0.0).then_some((v * 16.0, true));
        }
        if let Ok(v) = t.parse::<f32>() {
            if v.is_finite() && v >= 0.0 {
                return Some((v, false));
            }
        }
        return None;
    }
    // Dynamic numeric stroke-<n> (e.g. stroke-0, stroke-1, stroke-2, stroke-3, stroke-1.5)
    if rest.starts_with('-') || rest.starts_with('+') {
        return None;
    }
    let v: f32 = rest.parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some((v, false))
}

fn try_apply_motion_svg_a11y_token<T: StyleSink>(
    sink: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    // Section 11: Transitions & Animation (#144..#149) + Section 15 Accessibility (#184 + sr-only)
    match token {
        "transition" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::Default));
            return Ok(true);
        }
        "transition-all" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::All));
            return Ok(true);
        }
        "transition-colors" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::Colors));
            return Ok(true);
        }
        "transition-opacity" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::Opacity));
            return Ok(true);
        }
        "transition-shadow" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::Shadow));
            return Ok(true);
        }
        "transition-transform" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::Transform));
            return Ok(true);
        }
        "transition-none" => {
            sink.push_op(StyleOp::TransitionProperty(TransitionProperty::None));
            return Ok(true);
        }
        "transition-normal" => {
            sink.push_op(StyleOp::TransitionBehavior(TransitionBehavior::Normal));
            return Ok(true);
        }
        "transition-discrete" => {
            sink.push_op(StyleOp::TransitionBehavior(TransitionBehavior::Discrete));
            return Ok(true);
        }
        "duration-initial" => {
            sink.push_op(StyleOp::TransitionDurationInitial);
            return Ok(true);
        }
        "ease-linear" => {
            sink.push_op(StyleOp::TransitionTiming(TransitionTiming::Linear));
            return Ok(true);
        }
        "ease-in" => {
            sink.push_op(StyleOp::TransitionTiming(TransitionTiming::In));
            return Ok(true);
        }
        "ease-out" => {
            sink.push_op(StyleOp::TransitionTiming(TransitionTiming::Out));
            return Ok(true);
        }
        "ease-in-out" => {
            sink.push_op(StyleOp::TransitionTiming(TransitionTiming::InOut));
            return Ok(true);
        }
        "ease-initial" => {
            sink.push_op(StyleOp::TransitionTiming(TransitionTiming::Initial));
            return Ok(true);
        }
        "animate-none" => {
            sink.push_op(StyleOp::Animation(AnimationPreset::None));
            return Ok(true);
        }
        "animate-spin" => {
            sink.push_op(StyleOp::Animation(AnimationPreset::Spin));
            return Ok(true);
        }
        "animate-ping" => {
            sink.push_op(StyleOp::Animation(AnimationPreset::Ping));
            return Ok(true);
        }
        "animate-pulse" => {
            sink.push_op(StyleOp::Animation(AnimationPreset::Pulse));
            return Ok(true);
        }
        "animate-bounce" => {
            sink.push_op(StyleOp::Animation(AnimationPreset::Bounce));
            return Ok(true);
        }
        "forced-color-adjust-auto" => {
            sink.push_op(StyleOp::ForcedColorAdjust(ForcedColorAdjust::Auto));
            return Ok(true);
        }
        "forced-color-adjust-none" => {
            sink.push_op(StyleOp::ForcedColorAdjust(ForcedColorAdjust::None));
            return Ok(true);
        }
        "sr-only" => {
            sink.push_op(StyleOp::SrOnly(true));
            return Ok(true);
        }
        "not-sr-only" => {
            sink.push_op(StyleOp::SrOnly(false));
            return Ok(true);
        }
        _ => {}
    }

    // #144 arbitrary transition-[...] and Tailwind v4 shorthand transition-(--custom-prop)
    if let Some(var_name) = token
        .strip_prefix("transition-(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let t = var_name.trim();
        if !t.starts_with("--") || t.len() <= 2 {
            return Err(ParseError::unknown(raw_token));
        }
        sink.set_text_str(TextStrSlot::TransitionPropertyCustom, &format!("var({t})"));
        return Ok(true);
    }
    if let Some(inner) = token
        .strip_prefix("transition-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let normalized = inner.replace('_', " ");
        let trimmed = normalized.trim();
        if trimmed.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        match trimmed {
            "none" => sink.push_op(StyleOp::TransitionProperty(TransitionProperty::None)),
            "all" => sink.push_op(StyleOp::TransitionProperty(TransitionProperty::All)),
            _ => sink.set_text_str(TextStrSlot::TransitionPropertyCustom, trimmed),
        }
        return Ok(true);
    }

    // #146 duration-<ms>, duration-(--custom-prop), and duration-[...]
    if let Some(rest) = token.strip_prefix("duration-") {
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::DurationCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if trimmed.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            if trimmed == "initial" {
                sink.push_op(StyleOp::TransitionDurationInitial);
            } else if let Some(ms) = parse_css_time_ms(trimmed, false) {
                sink.push_op(StyleOp::TransitionDuration(ms));
            } else if trimmed.starts_with("var(") || trimmed.starts_with("calc(") {
                sink.set_text_str(TextStrSlot::DurationCustom, trimmed);
            } else {
                return Err(ParseError::unknown(raw_token));
            }
            return Ok(true);
        }
        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
            let ms: u32 = rest
                .parse()
                .map_err(|_| ParseError::unknown(raw_token))?;
            sink.push_op(StyleOp::TransitionDuration(ms as f32));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #147 ease-(--custom-prop) and ease-[...]
    if let Some(var_name) = token
        .strip_prefix("ease-(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let t = var_name.trim();
        if !t.starts_with("--") || t.len() <= 2 {
            return Err(ParseError::unknown(raw_token));
        }
        sink.set_text_str(TextStrSlot::EaseCustom, &format!("var({t})"));
        return Ok(true);
    }
    if let Some(inner) = token
        .strip_prefix("ease-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let normalized = inner.replace('_', " ");
        let trimmed = normalized.trim();
        if trimmed.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        match trimmed {
            "linear" => sink.push_op(StyleOp::TransitionTiming(TransitionTiming::Linear)),
            "ease-in" => sink.push_op(StyleOp::TransitionTiming(TransitionTiming::In)),
            "ease-out" => sink.push_op(StyleOp::TransitionTiming(TransitionTiming::Out)),
            "ease-in-out" => sink.push_op(StyleOp::TransitionTiming(TransitionTiming::InOut)),
            "initial" => sink.push_op(StyleOp::TransitionTiming(TransitionTiming::Initial)),
            _ => {
                if let Some([x1, y1, x2, y2]) = parse_cubic_bezier_args(trimmed) {
                    sink.push_op(StyleOp::TransitionBezierP1(x1, y1));
                    sink.push_op(StyleOp::TransitionBezierP2(x2, y2));
                } else if let Some((count, pos)) = parse_steps_args(trimmed) {
                    sink.push_op(StyleOp::TransitionSteps { count, pos });
                } else {
                    sink.set_text_str(TextStrSlot::EaseCustom, trimmed);
                }
            }
        }
        return Ok(true);
    }

    // #148 delay-<ms>, delay-(--custom-prop), and delay-[...]
    if let Some(rest) = token.strip_prefix("delay-") {
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::DelayCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if trimmed.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            if let Some(ms) = parse_css_time_ms(trimmed, true) {
                sink.push_op(StyleOp::TransitionDelay(ms));
            } else if trimmed.starts_with("var(") || trimmed.starts_with("calc(") {
                sink.set_text_str(TextStrSlot::DelayCustom, trimmed);
            } else {
                return Err(ParseError::unknown(raw_token));
            }
            return Ok(true);
        }
        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
            let ms: u32 = rest
                .parse()
                .map_err(|_| ParseError::unknown(raw_token))?;
            sink.push_op(StyleOp::TransitionDelay(ms as f32));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #149 animate-(--custom-prop) and animate-[...]
    if let Some(var_name) = token
        .strip_prefix("animate-(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let t = var_name.trim();
        if !t.starts_with("--") || t.len() <= 2 {
            return Err(ParseError::unknown(raw_token));
        }
        sink.set_text_str(TextStrSlot::AnimationCustom, &format!("var({t})"));
        return Ok(true);
    }
    if let Some(inner) = token
        .strip_prefix("animate-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let normalized = inner.replace('_', " ");
        let trimmed = normalized.trim();
        if trimmed.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }
        if trimmed == "none" {
            sink.push_op(StyleOp::Animation(AnimationPreset::None));
        } else {
            sink.set_text_str(TextStrSlot::AnimationCustom, trimmed);
        }
        return Ok(true);
    }

    // Section 14: SVG #181 fill-*
    if let Some(rest) = token.strip_prefix("fill-") {
        let paint = parse_svg_paint_rest(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::SvgFill(paint));
        return Ok(true);
    }

    // Section 14: SVG #182 stroke-* (color) & #183 stroke-<n> / stroke-[<len>] (width)
    if let Some(rest) = token.strip_prefix("stroke-") {
        if let Some((val, is_px)) = parse_stroke_width_rest(rest) {
            sink.push_op(StyleOp::SvgStrokeWidth { val, is_px });
            return Ok(true);
        }
        if let Some(paint) = parse_svg_paint_rest(rest) {
            sink.push_op(StyleOp::SvgStroke(paint));
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    Ok(false)
}

fn parse_scrollbar_color_part(rest: &str) -> Option<ScrollbarColorPart> {
    match rest {
        "auto" => Some(ScrollbarColorPart::Auto),
        "inherit" => Some(ScrollbarColorPart::Inherit),
        "current" => Some(ScrollbarColorPart::Current),
        "transparent" => Some(ScrollbarColorPart::Color(IssColor::TRANSPARENT)),
        _ => parse_color_token(rest).map(ScrollbarColorPart::Color),
    }
}

/// Parses all 20 Tailwind CSS v4 Section 13 Interactivity pages (`#161..#180`).
fn try_apply_interactivity_token<T: StyleSink + ?Sized>(
    sink: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    // Exact keyword tokens across #161..#180
    match token {
        // #162 appearance
        "appearance-none" => {
            sink.push_op(StyleOp::Appearance(Appearance::None));
            return Ok(true);
        }
        "appearance-auto" => {
            sink.push_op(StyleOp::Appearance(Appearance::Auto));
            return Ok(true);
        }
        // #164 color-scheme
        "scheme-normal" => {
            sink.push_op(StyleOp::ColorScheme(ColorScheme::Normal));
            return Ok(true);
        }
        "scheme-dark" => {
            sink.push_op(StyleOp::ColorScheme(ColorScheme::Dark));
            return Ok(true);
        }
        "scheme-light" => {
            sink.push_op(StyleOp::ColorScheme(ColorScheme::Light));
            return Ok(true);
        }
        "scheme-light-dark" => {
            sink.push_op(StyleOp::ColorScheme(ColorScheme::LightDark));
            return Ok(true);
        }
        "scheme-only-dark" => {
            sink.push_op(StyleOp::ColorScheme(ColorScheme::OnlyDark));
            return Ok(true);
        }
        "scheme-only-light" => {
            sink.push_op(StyleOp::ColorScheme(ColorScheme::OnlyLight));
            return Ok(true);
        }
        // #166 field-sizing
        "field-sizing-fixed" => {
            sink.push_op(StyleOp::FieldSizing(FieldSizing::Fixed));
            return Ok(true);
        }
        "field-sizing-content" => {
            sink.push_op(StyleOp::FieldSizing(FieldSizing::Content));
            return Ok(true);
        }
        // #167 pointer-events
        "pointer-events-none" => {
            sink.push_op(StyleOp::PointerEvents(PointerEvents::None));
            return Ok(true);
        }
        "pointer-events-auto" => {
            sink.push_op(StyleOp::PointerEvents(PointerEvents::Auto));
            return Ok(true);
        }
        // #168 resize
        "resize-none" => {
            sink.push_op(StyleOp::Resize(Resize::None));
            return Ok(true);
        }
        "resize" => {
            sink.push_op(StyleOp::Resize(Resize::Both));
            return Ok(true);
        }
        "resize-y" => {
            sink.push_op(StyleOp::Resize(Resize::Vertical));
            return Ok(true);
        }
        "resize-x" => {
            sink.push_op(StyleOp::Resize(Resize::Horizontal));
            return Ok(true);
        }
        // #169 scroll-behavior
        "scroll-auto" => {
            sink.push_op(StyleOp::ScrollBehavior(ScrollBehavior::Auto));
            return Ok(true);
        }
        "scroll-smooth" => {
            sink.push_op(StyleOp::ScrollBehavior(ScrollBehavior::Smooth));
            return Ok(true);
        }
        // #170 scrollbar-color auto
        "scrollbar-color-auto" => {
            sink.push_op(StyleOp::ScrollbarColorAuto);
            return Ok(true);
        }
        // #171 scrollbar-width (Tailwind v4.3)
        "scrollbar-auto" => {
            sink.push_op(StyleOp::ScrollbarWidth(ScrollbarWidth::Auto));
            return Ok(true);
        }
        "scrollbar-thin" => {
            sink.push_op(StyleOp::ScrollbarWidth(ScrollbarWidth::Thin));
            return Ok(true);
        }
        "scrollbar-none" => {
            sink.push_op(StyleOp::ScrollbarWidth(ScrollbarWidth::None));
            return Ok(true);
        }
        // #172 scrollbar-gutter (Tailwind v4.3)
        "scrollbar-gutter-auto" => {
            sink.push_op(StyleOp::ScrollbarGutter(ScrollbarGutter::Auto));
            return Ok(true);
        }
        "scrollbar-gutter-stable" => {
            sink.push_op(StyleOp::ScrollbarGutter(ScrollbarGutter::Stable));
            return Ok(true);
        }
        "scrollbar-gutter-both" | "scrollbar-gutter-both-edges" => {
            sink.push_op(StyleOp::ScrollbarGutter(ScrollbarGutter::StableBothEdges));
            return Ok(true);
        }
        // #175 scroll-snap-align
        "snap-start" => {
            sink.push_op(StyleOp::ScrollSnapAlign(ScrollSnapAlign::Start));
            return Ok(true);
        }
        "snap-end" => {
            sink.push_op(StyleOp::ScrollSnapAlign(ScrollSnapAlign::End));
            return Ok(true);
        }
        "snap-center" => {
            sink.push_op(StyleOp::ScrollSnapAlign(ScrollSnapAlign::Center));
            return Ok(true);
        }
        "snap-align-none" => {
            sink.push_op(StyleOp::ScrollSnapAlign(ScrollSnapAlign::None));
            return Ok(true);
        }
        // #176 scroll-snap-stop
        "snap-normal" => {
            sink.push_op(StyleOp::ScrollSnapStop(ScrollSnapStop::Normal));
            return Ok(true);
        }
        "snap-always" => {
            sink.push_op(StyleOp::ScrollSnapStop(ScrollSnapStop::Always));
            return Ok(true);
        }
        // #177 scroll-snap-type
        "snap-none" => {
            sink.push_op(StyleOp::ScrollSnapType(ScrollSnapType::None));
            return Ok(true);
        }
        "snap-x" => {
            sink.push_op(StyleOp::ScrollSnapType(ScrollSnapType::X));
            return Ok(true);
        }
        "snap-y" => {
            sink.push_op(StyleOp::ScrollSnapType(ScrollSnapType::Y));
            return Ok(true);
        }
        "snap-both" => {
            sink.push_op(StyleOp::ScrollSnapType(ScrollSnapType::Both));
            return Ok(true);
        }
        "snap-mandatory" => {
            sink.push_op(StyleOp::ScrollSnapStrictness(ScrollSnapStrictness::Mandatory));
            return Ok(true);
        }
        "snap-proximity" => {
            sink.push_op(StyleOp::ScrollSnapStrictness(ScrollSnapStrictness::Proximity));
            return Ok(true);
        }
        // #178 touch-action
        "touch-auto" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::AUTO));
            return Ok(true);
        }
        "touch-none" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::NONE));
            return Ok(true);
        }
        "touch-pan-x" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PAN_X));
            return Ok(true);
        }
        "touch-pan-left" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PAN_LEFT));
            return Ok(true);
        }
        "touch-pan-right" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PAN_RIGHT));
            return Ok(true);
        }
        "touch-pan-y" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PAN_Y));
            return Ok(true);
        }
        "touch-pan-up" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PAN_UP));
            return Ok(true);
        }
        "touch-pan-down" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PAN_DOWN));
            return Ok(true);
        }
        "touch-pinch-zoom" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::PINCH_ZOOM));
            return Ok(true);
        }
        "touch-manipulation" => {
            sink.push_op(StyleOp::TouchAction(TouchAction::MANIPULATION));
            return Ok(true);
        }
        // #179 user-select
        "select-none" => {
            sink.push_op(StyleOp::UserSelect(UserSelect::None));
            return Ok(true);
        }
        "select-text" => {
            sink.push_op(StyleOp::UserSelect(UserSelect::Text));
            return Ok(true);
        }
        "select-all" => {
            sink.push_op(StyleOp::UserSelect(UserSelect::All));
            return Ok(true);
        }
        "select-auto" => {
            sink.push_op(StyleOp::UserSelect(UserSelect::Auto));
            return Ok(true);
        }
        // #180 will-change
        "will-change-auto" => {
            sink.push_op(StyleOp::WillChange(WillChange::Auto));
            return Ok(true);
        }
        "will-change-scroll" => {
            sink.push_op(StyleOp::WillChange(WillChange::Scroll));
            return Ok(true);
        }
        "will-change-contents" => {
            sink.push_op(StyleOp::WillChange(WillChange::Contents));
            return Ok(true);
        }
        "will-change-transform" => {
            sink.push_op(StyleOp::WillChange(WillChange::Transform));
            return Ok(true);
        }
        _ => {}
    }

    // #161 accent-color
    if let Some(rest) = token.strip_prefix("accent-") {
        match rest {
            "auto" => {
                sink.push_op(StyleOp::AccentColor(AccentColor::Auto));
                return Ok(true);
            }
            "inherit" => {
                sink.push_op(StyleOp::AccentColor(AccentColor::Inherit));
                return Ok(true);
            }
            "current" => {
                sink.push_op(StyleOp::AccentColor(AccentColor::Current));
                return Ok(true);
            }
            "transparent" => {
                sink.push_op(StyleOp::AccentColor(AccentColor::Color(IssColor::TRANSPARENT)));
                return Ok(true);
            }
            _ => {}
        }
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::AccentColorCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            sink.push_op(StyleOp::AccentColor(AccentColor::Color(color)));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if !trimmed.is_empty() && (trimmed.starts_with("var(") || trimmed.starts_with("color-mix(")) {
                sink.set_text_str(TextStrSlot::AccentColorCustom, trimmed);
                return Ok(true);
            }
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #163 caret-color
    if let Some(rest) = token.strip_prefix("caret-") {
        match rest {
            "auto" => {
                sink.push_op(StyleOp::CaretColor(CaretColor::Auto));
                return Ok(true);
            }
            "inherit" => {
                sink.push_op(StyleOp::CaretColor(CaretColor::Inherit));
                return Ok(true);
            }
            "current" => {
                sink.push_op(StyleOp::CaretColor(CaretColor::Current));
                return Ok(true);
            }
            "transparent" => {
                sink.push_op(StyleOp::CaretColor(CaretColor::Color(IssColor::TRANSPARENT)));
                return Ok(true);
            }
            _ => {}
        }
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::CaretColorCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(color) = parse_color_token(rest) {
            sink.push_op(StyleOp::CaretColor(CaretColor::Color(color)));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if !trimmed.is_empty() && (trimmed.starts_with("var(") || trimmed.starts_with("color-mix(")) {
                sink.set_text_str(TextStrSlot::CaretColorCustom, trimmed);
                return Ok(true);
            }
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #165 cursor (all 36 named Tailwind v4 cursor utilities + cursor-[...] + cursor-(--var))
    if let Some(rest) = token.strip_prefix("cursor-") {
        let named = match rest {
            "auto" => Some(Cursor::Auto),
            "default" => Some(Cursor::Default),
            "pointer" => Some(Cursor::Pointer),
            "wait" => Some(Cursor::Wait),
            "text" => Some(Cursor::Text),
            "move" => Some(Cursor::Move),
            "help" => Some(Cursor::Help),
            "not-allowed" => Some(Cursor::NotAllowed),
            "none" => Some(Cursor::None),
            "context-menu" => Some(Cursor::ContextMenu),
            "progress" => Some(Cursor::Progress),
            "cell" => Some(Cursor::Cell),
            "crosshair" => Some(Cursor::Crosshair),
            "vertical-text" => Some(Cursor::VerticalText),
            "alias" => Some(Cursor::Alias),
            "copy" => Some(Cursor::Copy),
            "no-drop" => Some(Cursor::NoDrop),
            "grab" => Some(Cursor::Grab),
            "grabbing" => Some(Cursor::Grabbing),
            "all-scroll" => Some(Cursor::AllScroll),
            "col-resize" => Some(Cursor::ColResize),
            "row-resize" => Some(Cursor::RowResize),
            "n-resize" => Some(Cursor::NResize),
            "e-resize" => Some(Cursor::EResize),
            "s-resize" => Some(Cursor::SResize),
            "w-resize" => Some(Cursor::WResize),
            "ne-resize" => Some(Cursor::NeResize),
            "nw-resize" => Some(Cursor::NwResize),
            "se-resize" => Some(Cursor::SeResize),
            "sw-resize" => Some(Cursor::SwResize),
            "ew-resize" => Some(Cursor::EwResize),
            "ns-resize" => Some(Cursor::NsResize),
            "nesw-resize" => Some(Cursor::NeswResize),
            "nwse-resize" => Some(Cursor::NwseResize),
            "zoom-in" => Some(Cursor::ZoomIn),
            "zoom-out" => Some(Cursor::ZoomOut),
            _ => None,
        };
        if let Some(cur) = named {
            sink.push_op(StyleOp::Cursor(cur));
            return Ok(true);
        }
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::CursorCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if trimmed.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::CursorCustom, trimmed);
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #170 scrollbar-color (`scrollbar-thumb-*`, `scrollbar-track-*`, `scrollbar-color-[...]`)
    if let Some(rest) = token.strip_prefix("scrollbar-thumb-") {
        let part = parse_scrollbar_color_part(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::ScrollbarThumb(part));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("scrollbar-track-") {
        let part = parse_scrollbar_color_part(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::ScrollbarTrack(part));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("scrollbar-color-") {
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::ScrollbarColorCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if trimmed.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            if trimmed == "auto" {
                sink.push_op(StyleOp::ScrollbarColorAuto);
            } else {
                // If two colors are specified (e.g. `[#0ea5e9_#18181b]`), parse both into thumb & track!
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if parts.len() == 2 {
                    if let (Some(th), Some(tr)) = (
                        parse_scrollbar_color_part(parts[0]).or_else(|| {
                            parse_color_token(&format!("[{}]", parts[0])).map(ScrollbarColorPart::Color)
                        }),
                        parse_scrollbar_color_part(parts[1]).or_else(|| {
                            parse_color_token(&format!("[{}]", parts[1])).map(ScrollbarColorPart::Color)
                        }),
                    ) {
                        sink.push_op(StyleOp::ScrollbarThumb(th));
                        sink.push_op(StyleOp::ScrollbarTrack(tr));
                        return Ok(true);
                    }
                }
                sink.set_text_str(TextStrSlot::ScrollbarColorCustom, trimmed);
            }
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #180 will-change-[...] and will-change-(--var)
    if let Some(rest) = token.strip_prefix("will-change-") {
        if let Some(var_name) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let t = var_name.trim();
            if !t.starts_with("--") || t.len() <= 2 {
                return Err(ParseError::unknown(raw_token));
            }
            sink.set_text_str(TextStrSlot::WillChangeCustom, &format!("var({t})"));
            return Ok(true);
        }
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let normalized = inner.replace('_', " ");
            let trimmed = normalized.trim();
            if trimmed.is_empty() {
                return Err(ParseError::unknown(raw_token));
            }
            match trimmed {
                "auto" => sink.push_op(StyleOp::WillChange(WillChange::Auto)),
                "scroll-position" => sink.push_op(StyleOp::WillChange(WillChange::Scroll)),
                "contents" => sink.push_op(StyleOp::WillChange(WillChange::Contents)),
                "transform" => sink.push_op(StyleOp::WillChange(WillChange::Transform)),
                _ => sink.set_text_str(TextStrSlot::WillChangeCustom, trimmed),
            }
            return Ok(true);
        }
        return Err(ParseError::unknown(raw_token));
    }

    // #173 scroll-margin (supports negative `-scroll-m-*`, logical `ms`/`me`/`mbs`/`mbe`, arbitrary `[...]`)
    let (neg, stok) = match token.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, token),
    };
    if let Some(after) = stok.strip_prefix("scroll-m") {
        let (mask, rest) = if let Some(r) = after.strip_prefix('-') {
            (0b1111u8, r)
        } else if let Some(r) = after.strip_prefix("x-") {
            (0b1010u8, r)
        } else if let Some(r) = after.strip_prefix("y-") {
            (0b0101u8, r)
        } else if let Some(r) = after.strip_prefix("t-") {
            (0b0001u8, r)
        } else if let Some(r) = after.strip_prefix("r-") {
            (0b0010u8, r)
        } else if let Some(r) = after.strip_prefix("b-") {
            (0b0100u8, r)
        } else if let Some(r) = after.strip_prefix("l-") {
            (0b1000u8, r)
        } else if let Some(r) = after.strip_prefix("s-") {
            (0b1000u8, r)
        } else if let Some(r) = after.strip_prefix("e-") {
            (0b0010u8, r)
        } else if let Some(r) = after.strip_prefix("bs-") {
            (0b0001u8, r)
        } else if let Some(r) = after.strip_prefix("be-") {
            (0b0100u8, r)
        } else {
            return Err(ParseError::unknown(raw_token));
        };
        let px = parse_signed_spacing_value(rest, neg).ok_or_else(|| ParseError::unknown(raw_token))?;
        sink.push_op(StyleOp::ScrollMargin { mask, px });
        return Ok(true);
    }

    // #174 scroll-padding (non-negative, logical `ps`/`pe`/`pbs`/`pbe`, arbitrary `[...]`)
    if !neg {
        if let Some(after) = token.strip_prefix("scroll-p") {
            let (mask, rest) = if let Some(r) = after.strip_prefix('-') {
                (0b1111u8, r)
            } else if let Some(r) = after.strip_prefix("x-") {
                (0b1010u8, r)
            } else if let Some(r) = after.strip_prefix("y-") {
                (0b0101u8, r)
            } else if let Some(r) = after.strip_prefix("t-") {
                (0b0001u8, r)
            } else if let Some(r) = after.strip_prefix("r-") {
                (0b0010u8, r)
            } else if let Some(r) = after.strip_prefix("b-") {
                (0b0100u8, r)
            } else if let Some(r) = after.strip_prefix("l-") {
                (0b1000u8, r)
            } else if let Some(r) = after.strip_prefix("s-") {
                (0b1000u8, r)
            } else if let Some(r) = after.strip_prefix("e-") {
                (0b0010u8, r)
            } else if let Some(r) = after.strip_prefix("bs-") {
                (0b0001u8, r)
            } else if let Some(r) = after.strip_prefix("be-") {
                (0b0100u8, r)
            } else {
                return Err(ParseError::unknown(raw_token));
            };
            let px = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
            sink.push_op(StyleOp::ScrollPadding { mask, px });
            return Ok(true);
        }
    }

    Ok(false)
}
