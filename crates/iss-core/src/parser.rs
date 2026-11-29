//! Strict Tailwind CSS v4 utility class parser.
//!
//! Also supports strictly opt-in **ISS Desktop Extensions** (`glass-sheet-dark/light`,
//! `glass-sidebar`, `glass-pane-dark/light`, `glass-card-dark/light`, `glass-input-dark/light`)
//! calibrated for `wgpu` linear-sRGB compositing.

use std::fmt;

use crate::color::{parse_color_token, IssColor};
use crate::style::{
    AlignItems, AspectRatio, BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside, Clear, Columns,
    Display, FlexDirection, Float, FontFamily, FontWeight, Isolation, IssLength, IssOffset,
    IssStyle, JustifyContent, LineHeight, ObjectFit, ObjectPosition, Overflow, OverscrollBehavior,
    Position, ShadowPreset, StateStyle, StylePatch, TextAlign, Visibility, ZIndex,
};

/// Error returned when parsing a Tailwind utility class list fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub token: String,
    pub message: String,
}

impl ParseError {
    pub fn unknown(token: &str) -> Self {
        Self {
            token: token.to_owned(),
            message: format!("unknown Tailwind class '{token}'"),
        }
    }

    pub fn invalid(token: &str, reason: &str) -> Self {
        Self {
            token: token.to_owned(),
            message: format!("invalid Tailwind class '{token}': {reason}"),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StateVariant {
    Hover,
    Active,
    Focus,
    Disabled,
}

/// Unified mutation interface implemented for both [`IssStyle`] and [`StylePatch`] so base,
/// responsive (`sm:`/`md:`/`lg:`/`xl:`), and dark (`dark:`) prefixes share one exact parser.
trait StyleTarget {
    fn set_pad(&mut self, top: Option<f32>, right: Option<f32>, bottom: Option<f32>, left: Option<f32>);
    fn set_margin(&mut self, top: Option<f32>, right: Option<f32>, bottom: Option<f32>, left: Option<f32>, clear_x_auto: bool);
    fn set_margin_x_auto(&mut self);
    fn set_gap(&mut self, x: Option<f32>, y: Option<f32>);
    fn set_width(&mut self, len: IssLength);
    fn set_height(&mut self, len: IssLength);
    fn set_min_width(&mut self, len: IssLength);
    fn set_max_width(&mut self, len: IssLength);
    fn set_min_height(&mut self, len: IssLength);
    fn set_max_height(&mut self, len: IssLength);
    fn set_aspect_ratio(&mut self, ar: AspectRatio);
    fn set_columns(&mut self, cols: Columns);
    fn set_break_before(&mut self, b: BreakEdge);
    fn set_break_after(&mut self, b: BreakEdge);
    fn set_break_inside(&mut self, b: BreakInside);
    fn set_box_decoration_break(&mut self, b: BoxDecorationBreak);
    fn set_box_sizing(&mut self, b: BoxSizing);
    fn set_display(&mut self, d: Display);
    fn set_visibility(&mut self, v: Visibility);
    fn set_float(&mut self, f: Float);
    fn set_clear(&mut self, c: Clear);
    fn set_isolation(&mut self, i: Isolation);
    fn set_object_fit(&mut self, f: ObjectFit);
    fn set_object_position(&mut self, p: ObjectPosition);
    fn set_flex_direction(&mut self, dir: FlexDirection);
    fn set_grid_cols(&mut self, cols: u8);
    fn set_align_items(&mut self, a: AlignItems);
    fn set_justify_content(&mut self, j: JustifyContent);
    fn set_flex_grow(&mut self);
    fn set_flex_shrink_zero(&mut self);
    fn set_overflow(&mut self, x: Option<Overflow>, y: Option<Overflow>);
    fn set_overscroll(&mut self, x: Option<OverscrollBehavior>, y: Option<OverscrollBehavior>);
    fn set_position(&mut self, p: Position);
    fn set_pos(
        &mut self,
        top: Option<IssOffset>,
        right: Option<IssOffset>,
        bottom: Option<IssOffset>,
        left: Option<IssOffset>,
    );
    fn set_z_index(&mut self, z: ZIndex);
    fn set_bg(&mut self, c: IssColor);
    fn set_opacity(&mut self, op: f32);
    fn set_border_widths(&mut self, top: Option<f32>, right: Option<f32>, bottom: Option<f32>, left: Option<f32>);
    fn set_border_color(&mut self, c: IssColor);
    fn set_border_radius_corners(&mut self, corners: [Option<f32>; 4]);
    fn set_ring_width(&mut self, w: f32);
    fn set_ring_color(&mut self, c: IssColor);
    fn set_divide_x(&mut self, w: f32);
    fn set_divide_y(&mut self, w: f32);
    fn set_divide_color(&mut self, c: IssColor);
    fn set_font_size(&mut self, sz: f32, paired_lh: Option<f32>);
    fn set_line_height(&mut self, lh: LineHeight);
    fn set_font_weight(&mut self, fw: FontWeight);
    fn set_font_family(&mut self, ff: FontFamily);
    fn set_text_color(&mut self, c: IssColor);
    fn set_text_align(&mut self, ta: TextAlign);
    fn set_whitespace_nowrap(&mut self);
    fn set_truncate(&mut self);
    fn set_shadow(&mut self, sh: ShadowPreset);
    fn apply_glass(&mut self, preset: &str) -> bool;
}

impl StyleTarget for IssStyle {
    fn set_pad(&mut self, t: Option<f32>, r: Option<f32>, b: Option<f32>, l: Option<f32>) {
        if let Some(v) = t { self.pad_top = Some(v); }
        if let Some(v) = r { self.pad_right = Some(v); }
        if let Some(v) = b { self.pad_bottom = Some(v); }
        if let Some(v) = l { self.pad_left = Some(v); }
    }
    fn set_margin(&mut self, t: Option<f32>, r: Option<f32>, b: Option<f32>, l: Option<f32>, clear_x_auto: bool) {
        if let Some(v) = t { self.margin_top = Some(v); }
        if let Some(v) = r { self.margin_right = Some(v); }
        if let Some(v) = b { self.margin_bottom = Some(v); }
        if let Some(v) = l { self.margin_left = Some(v); }
        if clear_x_auto { self.margin_x_auto = false; }
    }
    fn set_margin_x_auto(&mut self) {
        self.margin_x_auto = true;
        self.margin_left = None;
        self.margin_right = None;
    }
    fn set_gap(&mut self, x: Option<f32>, y: Option<f32>) {
        if let Some(v) = x { self.gap_x = Some(v); }
        if let Some(v) = y { self.gap_y = Some(v); }
    }
    fn set_width(&mut self, len: IssLength) { self.width = Some(len); }
    fn set_height(&mut self, len: IssLength) { self.height = Some(len); }
    fn set_min_width(&mut self, len: IssLength) { self.min_width = Some(len); }
    fn set_max_width(&mut self, len: IssLength) { self.max_width = Some(len); }
    fn set_min_height(&mut self, len: IssLength) { self.min_height = Some(len); }
    fn set_max_height(&mut self, len: IssLength) { self.max_height = Some(len); }
    fn set_aspect_ratio(&mut self, ar: AspectRatio) { self.aspect_ratio = Some(ar); }
    fn set_columns(&mut self, cols: Columns) { self.columns = Some(cols); }
    fn set_break_before(&mut self, b: BreakEdge) { self.break_before = Some(b); }
    fn set_break_after(&mut self, b: BreakEdge) { self.break_after = Some(b); }
    fn set_break_inside(&mut self, b: BreakInside) { self.break_inside = Some(b); }
    fn set_box_decoration_break(&mut self, b: BoxDecorationBreak) { self.box_decoration_break = Some(b); }
    fn set_box_sizing(&mut self, b: BoxSizing) { self.box_sizing = Some(b); }
    fn set_display(&mut self, d: Display) {
        self.display = Some(d);
        self.display_flex = matches!(d, Display::Flex | Display::InlineFlex);
        self.display_grid = matches!(d, Display::Grid | Display::InlineGrid);
    }
    fn set_visibility(&mut self, v: Visibility) { self.visibility = Some(v); }
    fn set_float(&mut self, f: Float) { self.float = Some(f); }
    fn set_clear(&mut self, c: Clear) { self.clear = Some(c); }
    fn set_isolation(&mut self, i: Isolation) { self.isolation = Some(i); }
    fn set_object_fit(&mut self, f: ObjectFit) { self.object_fit = Some(f); }
    fn set_object_position(&mut self, p: ObjectPosition) { self.object_position = Some(p); }
    fn set_flex_direction(&mut self, dir: FlexDirection) {
        self.display_flex = true;
        self.flex_direction = Some(dir);
    }
    fn set_grid_cols(&mut self, cols: u8) {
        self.display_grid = true;
        self.grid_cols = Some(cols);
    }
    fn set_align_items(&mut self, a: AlignItems) { self.align_items = Some(a); }
    fn set_justify_content(&mut self, j: JustifyContent) { self.justify_content = Some(j); }
    fn set_flex_grow(&mut self) { self.flex_grow = true; }
    fn set_flex_shrink_zero(&mut self) { self.flex_shrink_zero = true; }
    fn set_overflow(&mut self, x: Option<Overflow>, y: Option<Overflow>) {
        if let Some(v) = x { self.overflow_x = Some(v); }
        if let Some(v) = y { self.overflow_y = Some(v); }
    }
    fn set_overscroll(&mut self, x: Option<OverscrollBehavior>, y: Option<OverscrollBehavior>) {
        if let Some(v) = x { self.overscroll_x = Some(v); }
        if let Some(v) = y { self.overscroll_y = Some(v); }
    }
    fn set_position(&mut self, p: Position) { self.position = Some(p); }
    fn set_pos(
        &mut self,
        t: Option<IssOffset>,
        r: Option<IssOffset>,
        b: Option<IssOffset>,
        l: Option<IssOffset>,
    ) {
        if let Some(v) = t { self.pos_top = Some(v); }
        if let Some(v) = r { self.pos_right = Some(v); }
        if let Some(v) = b { self.pos_bottom = Some(v); }
        if let Some(v) = l { self.pos_left = Some(v); }
    }
    fn set_z_index(&mut self, z: ZIndex) { self.z_index = Some(z); }
    fn set_bg(&mut self, c: IssColor) { self.bg = Some(c); }
    fn set_opacity(&mut self, op: f32) { self.opacity = Some(op); }
    fn set_border_widths(&mut self, t: Option<f32>, r: Option<f32>, b: Option<f32>, l: Option<f32>) {
        if let Some(v) = t { self.border_top = Some(v); }
        if let Some(v) = r { self.border_right = Some(v); }
        if let Some(v) = b { self.border_bottom = Some(v); }
        if let Some(v) = l { self.border_left = Some(v); }
    }
    fn set_border_color(&mut self, c: IssColor) { self.border_color = Some(c); }
    fn set_border_radius_corners(&mut self, corners: [Option<f32>; 4]) {
        let mut cur = self.border_radius.unwrap_or([0.0; 4]);
        for (i, opt) in corners.iter().enumerate() {
            if let Some(r) = opt {
                cur[i] = *r;
            }
        }
        self.border_radius = Some(cur);
    }
    fn set_ring_width(&mut self, w: f32) { self.ring_width = Some(w); }
    fn set_ring_color(&mut self, c: IssColor) { self.ring_color = Some(c); }
    fn set_divide_x(&mut self, w: f32) { self.divide_x = Some(w); }
    fn set_divide_y(&mut self, w: f32) { self.divide_y = Some(w); }
    fn set_divide_color(&mut self, c: IssColor) { self.divide_color = Some(c); }
    fn set_font_size(&mut self, sz: f32, paired_lh: Option<f32>) {
        self.font_size = Some(sz);
        self.paired_line_height = paired_lh;
    }
    fn set_line_height(&mut self, lh: LineHeight) { self.line_height = Some(lh); }
    fn set_font_weight(&mut self, fw: FontWeight) { self.font_weight = Some(fw); }
    fn set_font_family(&mut self, ff: FontFamily) { self.font_family = Some(ff); }
    fn set_text_color(&mut self, c: IssColor) { self.text_color = Some(c); }
    fn set_text_align(&mut self, ta: TextAlign) { self.text_align = Some(ta); }
    fn set_whitespace_nowrap(&mut self) { self.whitespace_nowrap = true; }
    fn set_truncate(&mut self) {
        self.truncate = true;
        self.whitespace_nowrap = true;
    }
    fn set_shadow(&mut self, sh: ShadowPreset) { self.shadow = Some(sh); }
    fn apply_glass(&mut self, preset: &str) -> bool {
        apply_glass_preset(self, preset)
    }
}

impl StyleTarget for StylePatch {
    fn set_pad(&mut self, t: Option<f32>, r: Option<f32>, b: Option<f32>, l: Option<f32>) {
        if let Some(v) = t { self.pad_top = Some(v); }
        if let Some(v) = r { self.pad_right = Some(v); }
        if let Some(v) = b { self.pad_bottom = Some(v); }
        if let Some(v) = l { self.pad_left = Some(v); }
    }
    fn set_margin(&mut self, t: Option<f32>, r: Option<f32>, b: Option<f32>, l: Option<f32>, clear_x_auto: bool) {
        if let Some(v) = t { self.margin_top = Some(v); }
        if let Some(v) = r { self.margin_right = Some(v); }
        if let Some(v) = b { self.margin_bottom = Some(v); }
        if let Some(v) = l { self.margin_left = Some(v); }
        if clear_x_auto { self.margin_x_auto = Some(false); }
    }
    fn set_margin_x_auto(&mut self) {
        self.margin_x_auto = Some(true);
        self.margin_left = None;
        self.margin_right = None;
    }
    fn set_gap(&mut self, x: Option<f32>, y: Option<f32>) {
        if let Some(v) = x { self.gap_x = Some(v); }
        if let Some(v) = y { self.gap_y = Some(v); }
    }
    fn set_width(&mut self, len: IssLength) { self.width = Some(len); }
    fn set_height(&mut self, len: IssLength) { self.height = Some(len); }
    fn set_min_width(&mut self, len: IssLength) { self.min_width = Some(len); }
    fn set_max_width(&mut self, len: IssLength) { self.max_width = Some(len); }
    fn set_min_height(&mut self, len: IssLength) { self.min_height = Some(len); }
    fn set_max_height(&mut self, len: IssLength) { self.max_height = Some(len); }
    fn set_aspect_ratio(&mut self, ar: AspectRatio) { self.aspect_ratio = Some(ar); }
    fn set_columns(&mut self, cols: Columns) { self.columns = Some(cols); }
    fn set_break_before(&mut self, b: BreakEdge) { self.break_before = Some(b); }
    fn set_break_after(&mut self, b: BreakEdge) { self.break_after = Some(b); }
    fn set_break_inside(&mut self, b: BreakInside) { self.break_inside = Some(b); }
    fn set_box_decoration_break(&mut self, b: BoxDecorationBreak) { self.box_decoration_break = Some(b); }
    fn set_box_sizing(&mut self, b: BoxSizing) { self.box_sizing = Some(b); }
    fn set_display(&mut self, d: Display) {
        self.display = Some(d);
        self.display_flex = Some(matches!(d, Display::Flex | Display::InlineFlex));
        self.display_grid = Some(matches!(d, Display::Grid | Display::InlineGrid));
    }
    fn set_visibility(&mut self, v: Visibility) { self.visibility = Some(v); }
    fn set_float(&mut self, f: Float) { self.float = Some(f); }
    fn set_clear(&mut self, c: Clear) { self.clear = Some(c); }
    fn set_isolation(&mut self, i: Isolation) { self.isolation = Some(i); }
    fn set_object_fit(&mut self, f: ObjectFit) { self.object_fit = Some(f); }
    fn set_object_position(&mut self, p: ObjectPosition) { self.object_position = Some(p); }
    fn set_flex_direction(&mut self, dir: FlexDirection) {
        self.display_flex = Some(true);
        self.flex_direction = Some(dir);
    }
    fn set_grid_cols(&mut self, cols: u8) {
        self.display_grid = Some(true);
        self.grid_cols = Some(cols);
    }
    fn set_align_items(&mut self, a: AlignItems) { self.align_items = Some(a); }
    fn set_justify_content(&mut self, j: JustifyContent) { self.justify_content = Some(j); }
    fn set_flex_grow(&mut self) { self.flex_grow = Some(true); }
    fn set_flex_shrink_zero(&mut self) { self.flex_shrink_zero = Some(true); }
    fn set_overflow(&mut self, x: Option<Overflow>, y: Option<Overflow>) {
        if let Some(v) = x { self.overflow_x = Some(v); }
        if let Some(v) = y { self.overflow_y = Some(v); }
    }
    fn set_overscroll(&mut self, x: Option<OverscrollBehavior>, y: Option<OverscrollBehavior>) {
        if let Some(v) = x { self.overscroll_x = Some(v); }
        if let Some(v) = y { self.overscroll_y = Some(v); }
    }
    fn set_position(&mut self, p: Position) { self.position = Some(p); }
    fn set_pos(
        &mut self,
        t: Option<IssOffset>,
        r: Option<IssOffset>,
        b: Option<IssOffset>,
        l: Option<IssOffset>,
    ) {
        if let Some(v) = t { self.pos_top = Some(v); }
        if let Some(v) = r { self.pos_right = Some(v); }
        if let Some(v) = b { self.pos_bottom = Some(v); }
        if let Some(v) = l { self.pos_left = Some(v); }
    }
    fn set_z_index(&mut self, z: ZIndex) { self.z_index = Some(z); }
    fn set_bg(&mut self, c: IssColor) { self.bg = Some(c); }
    fn set_opacity(&mut self, op: f32) { self.opacity = Some(op); }
    fn set_border_widths(&mut self, t: Option<f32>, r: Option<f32>, b: Option<f32>, l: Option<f32>) {
        if let Some(v) = t { self.border_top = Some(v); }
        if let Some(v) = r { self.border_right = Some(v); }
        if let Some(v) = b { self.border_bottom = Some(v); }
        if let Some(v) = l { self.border_left = Some(v); }
    }
    fn set_border_color(&mut self, c: IssColor) { self.border_color = Some(c); }
    fn set_border_radius_corners(&mut self, corners: [Option<f32>; 4]) {
        for (i, opt) in corners.iter().enumerate() {
            if let Some(r) = opt {
                self.border_radius[i] = Some(*r);
            }
        }
    }
    fn set_ring_width(&mut self, w: f32) { self.ring_width = Some(w); }
    fn set_ring_color(&mut self, c: IssColor) { self.ring_color = Some(c); }
    fn set_divide_x(&mut self, w: f32) { self.divide_x = Some(w); }
    fn set_divide_y(&mut self, w: f32) { self.divide_y = Some(w); }
    fn set_divide_color(&mut self, c: IssColor) { self.divide_color = Some(c); }
    fn set_font_size(&mut self, sz: f32, paired_lh: Option<f32>) {
        self.font_size = Some(sz);
        self.paired_line_height = paired_lh;
    }
    fn set_line_height(&mut self, lh: LineHeight) { self.line_height = Some(lh); }
    fn set_font_weight(&mut self, fw: FontWeight) { self.font_weight = Some(fw); }
    fn set_font_family(&mut self, ff: FontFamily) { self.font_family = Some(ff); }
    fn set_text_color(&mut self, c: IssColor) { self.text_color = Some(c); }
    fn set_text_align(&mut self, ta: TextAlign) { self.text_align = Some(ta); }
    fn set_whitespace_nowrap(&mut self) { self.whitespace_nowrap = Some(true); }
    fn set_truncate(&mut self) {
        self.truncate = Some(true);
        self.whitespace_nowrap = Some(true);
    }
    fn set_shadow(&mut self, sh: ShadowPreset) { self.shadow = Some(sh); }
    fn apply_glass(&mut self, preset: &str) -> bool {
        apply_glass_preset_patch(self, preset)
    }
}

/// Parses a whitespace-separated list of Tailwind CSS v4 utility classes into an [`IssStyle`].
pub fn parse_classes(input: &str) -> Result<IssStyle, ParseError> {
    let mut style = IssStyle::EMPTY;

    for token in input.split_whitespace() {
        apply_token(&mut style, token)?;
    }

    Ok(style)
}

fn apply_token(style: &mut IssStyle, raw_token: &str) -> Result<(), ParseError> {
    if let Some((prefix, rest)) = raw_token.split_once(':') {
        if rest.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }

        // Responsive breakpoints: sm:, md:, lg:, xl:
        match prefix {
            "sm" => {
                if rest.contains(':') {
                    return Err(ParseError::unknown(raw_token));
                }
                let patch = style.sm.get_or_insert(StylePatch::EMPTY);
                return apply_base_token(patch, rest, raw_token);
            }
            "md" => {
                if rest.contains(':') {
                    return Err(ParseError::unknown(raw_token));
                }
                let patch = style.md.get_or_insert(StylePatch::EMPTY);
                return apply_base_token(patch, rest, raw_token);
            }
            "lg" => {
                if rest.contains(':') {
                    return Err(ParseError::unknown(raw_token));
                }
                let patch = style.lg.get_or_insert(StylePatch::EMPTY);
                return apply_base_token(patch, rest, raw_token);
            }
            "xl" => {
                if rest.contains(':') {
                    return Err(ParseError::unknown(raw_token));
                }
                let patch = style.xl.get_or_insert(StylePatch::EMPTY);
                return apply_base_token(patch, rest, raw_token);
            }
            "dark" => {
                // Support `dark:hover:*`, `dark:active:*`, `dark:focus:*`, `dark:disabled:*`
                if let Some((sub_prefix, sub_rest)) = rest.split_once(':') {
                    if sub_rest.is_empty() || sub_rest.contains(':') {
                        return Err(ParseError::unknown(raw_token));
                    }
                    let target = match sub_prefix {
                        "hover" => &mut style.dark_hover,
                        "active" => &mut style.dark_active,
                        "focus" => &mut style.dark_focus,
                        "disabled" => &mut style.dark_disabled,
                        _ => return Err(ParseError::unknown(raw_token)),
                    };
                    return apply_state_token(target, sub_rest, raw_token);
                }
                let patch = style.dark.get_or_insert(StylePatch::EMPTY);
                return apply_base_token(patch, rest, raw_token);
            }
            _ => {}
        }

        // Interactive state prefixes: hover:, active:, focus:, disabled:
        let variant = match prefix {
            "hover" => StateVariant::Hover,
            "active" => StateVariant::Active,
            "focus" => StateVariant::Focus,
            "disabled" => StateVariant::Disabled,
            _ => return Err(ParseError::unknown(raw_token)),
        };
        if rest.contains(':') {
            return Err(ParseError::unknown(raw_token));
        }
        let target = match variant {
            StateVariant::Hover => &mut style.hover,
            StateVariant::Active => &mut style.active,
            StateVariant::Focus => &mut style.focus,
            StateVariant::Disabled => &mut style.disabled,
        };
        return apply_state_token(target, rest, raw_token);
    }

    apply_base_token(style, raw_token, raw_token)
}

fn apply_state_token(
    state: &mut StateStyle,
    token: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    if let Some(rest) = token.strip_prefix("bg-") {
        let color = parse_color_token(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        state.bg = Some(color);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("text-") {
        if let Some(color) = parse_color_token(rest) {
            state.text_color = Some(color);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if token == "border" {
        state.border_width = Some(1.0);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("border-") {
        if let Some(w) = parse_border_width(rest) {
            state.border_width = Some(w);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            state.border_color = Some(color);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if token == "ring" {
        state.ring_width = Some(1.0);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("ring-") {
        if let Some(w) = parse_ring_width(rest) {
            state.ring_width = Some(w);
            return Ok(());
        }
        if let Some(color) = parse_color_token(rest) {
            state.ring_color = Some(color);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(corners) = parse_rounded_token(token) {
        let mut cur = state.border_radius.unwrap_or([0.0; 4]);
        for (i, opt) in corners.iter().enumerate() {
            if let Some(r) = opt {
                cur[i] = *r;
            }
        }
        state.border_radius = Some(cur);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("shadow-") {
        let sh = parse_shadow(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        state.shadow = Some(sh);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("opacity-") {
        let op = parse_opacity(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        state.opacity = Some(op);
        return Ok(());
    }

    Err(ParseError::unknown(raw_token))
}

/// Applies ISS Desktop Extension glass presets (calibrated for `wgpu` linear-sRGB compositing).
pub(crate) fn apply_glass_preset(style: &mut IssStyle, preset: &str) -> bool {
    match preset {
        "glass-sheet-dark" => {
            style.bg = Some(IssColor::rgba(8, 10, 18, 143)); // 0.56 linear
            true
        }
        "glass-sheet-light" => {
            style.bg = Some(IssColor::rgba(255, 255, 255, 6)); // 0.025 linear
            true
        }
        "glass-sidebar" => {
            style.bg = Some(IssColor::rgba(4, 6, 14, 87)); // 0.34 linear
            style.border_radius = Some([16.0; 4]);
            true
        }
        "glass-pane-dark" => {
            style.bg = Some(IssColor::rgba(220, 228, 255, 8)); // 0.032 linear
            style.border_radius = Some([16.0; 4]);
            true
        }
        "glass-pane-light" => {
            style.bg = Some(IssColor::rgba(255, 255, 255, 29)); // 0.115 linear
            style.border_radius = Some([16.0; 4]);
            true
        }
        "glass-card-dark" => {
            style.bg = Some(IssColor::rgba(220, 228, 255, 10)); // 0.038 linear
            style.border_top = Some(1.0);
            style.border_right = Some(1.0);
            style.border_bottom = Some(1.0);
            style.border_left = Some(1.0);
            style.border_color = Some(IssColor::rgba(255, 255, 255, 26)); // 0.10 hairline
            style.border_radius = Some([12.0; 4]);
            true
        }
        "glass-card-light" => {
            style.bg = Some(IssColor::rgba(255, 255, 255, 36)); // 0.14 linear
            style.border_top = Some(1.0);
            style.border_right = Some(1.0);
            style.border_bottom = Some(1.0);
            style.border_left = Some(1.0);
            style.border_color = Some(IssColor::rgba(20, 20, 26, 23)); // 0.09 hairline
            style.border_radius = Some([12.0; 4]);
            true
        }
        "glass-input-dark" => {
            style.bg = Some(IssColor::rgba(6, 8, 14, 87)); // 0.34 linear
            style.border_top = Some(1.0);
            style.border_right = Some(1.0);
            style.border_bottom = Some(1.0);
            style.border_left = Some(1.0);
            style.border_color = Some(IssColor::rgba(255, 255, 255, 36)); // 0.14
            style.border_radius = Some([10.0; 4]);
            style.text_color = Some(IssColor::rgba(245, 245, 248, 255));
            style.hover.bg = Some(IssColor::rgba(6, 8, 14, 107)); // 0.42
            style.hover.border_color = Some(IssColor::rgba(255, 255, 255, 56)); // 0.22
            style.focus.bg = Some(IssColor::rgba(6, 8, 14, 122)); // 0.48
            style.focus.border_width = Some(1.25);
            style.focus.border_color = Some(IssColor::rgba(245, 224, 39, 166)); // 0.65
            style.disabled.bg = Some(IssColor::rgba(6, 8, 14, 56)); // 0.22
            style.disabled.border_color = Some(IssColor::rgba(255, 255, 255, 20)); // 0.08
            true
        }
        "glass-input-light" => {
            style.bg = Some(IssColor::rgba(255, 255, 255, 46)); // 0.18 linear
            style.border_top = Some(1.0);
            style.border_right = Some(1.0);
            style.border_bottom = Some(1.0);
            style.border_left = Some(1.0);
            style.border_color = Some(IssColor::rgba(20, 20, 26, 31)); // 0.12
            style.border_radius = Some([10.0; 4]);
            style.text_color = Some(IssColor::rgba(20, 20, 26, 255));
            style.hover.bg = Some(IssColor::rgba(255, 255, 255, 71)); // 0.28
            style.hover.border_color = Some(IssColor::rgba(20, 20, 26, 46)); // 0.18
            style.focus.bg = Some(IssColor::rgba(255, 255, 255, 92)); // 0.36
            style.focus.border_color = Some(IssColor::rgba(20, 20, 26, 66)); // 0.26
            style.disabled.bg = Some(IssColor::rgba(255, 255, 255, 31)); // 0.12
            style.disabled.border_color = Some(IssColor::rgba(20, 20, 26, 20)); // 0.08
            true
        }
        _ => false,
    }
}

pub(crate) fn apply_glass_preset_patch(patch: &mut StylePatch, preset: &str) -> bool {
    match preset {
        "glass-sheet-dark" => {
            patch.bg = Some(IssColor::rgba(8, 10, 18, 143));
            true
        }
        "glass-sheet-light" => {
            patch.bg = Some(IssColor::rgba(255, 255, 255, 6));
            true
        }
        "glass-sidebar" => {
            patch.bg = Some(IssColor::rgba(4, 6, 14, 87));
            patch.border_radius = [Some(16.0); 4];
            true
        }
        "glass-pane-dark" => {
            patch.bg = Some(IssColor::rgba(220, 228, 255, 8));
            patch.border_radius = [Some(16.0); 4];
            true
        }
        "glass-pane-light" => {
            patch.bg = Some(IssColor::rgba(255, 255, 255, 29));
            patch.border_radius = [Some(16.0); 4];
            true
        }
        "glass-card-dark" => {
            patch.bg = Some(IssColor::rgba(220, 228, 255, 10));
            patch.border_top = Some(1.0);
            patch.border_right = Some(1.0);
            patch.border_bottom = Some(1.0);
            patch.border_left = Some(1.0);
            patch.border_color = Some(IssColor::rgba(255, 255, 255, 26));
            patch.border_radius = [Some(12.0); 4];
            true
        }
        "glass-card-light" => {
            patch.bg = Some(IssColor::rgba(255, 255, 255, 36));
            patch.border_top = Some(1.0);
            patch.border_right = Some(1.0);
            patch.border_bottom = Some(1.0);
            patch.border_left = Some(1.0);
            patch.border_color = Some(IssColor::rgba(20, 20, 26, 23));
            patch.border_radius = [Some(12.0); 4];
            true
        }
        "glass-input-dark" => {
            patch.bg = Some(IssColor::rgba(6, 8, 14, 87));
            patch.border_top = Some(1.0);
            patch.border_right = Some(1.0);
            patch.border_bottom = Some(1.0);
            patch.border_left = Some(1.0);
            patch.border_color = Some(IssColor::rgba(255, 255, 255, 36));
            patch.border_radius = [Some(10.0); 4];
            patch.text_color = Some(IssColor::rgba(245, 245, 248, 255));
            true
        }
        "glass-input-light" => {
            patch.bg = Some(IssColor::rgba(255, 255, 255, 46));
            patch.border_top = Some(1.0);
            patch.border_right = Some(1.0);
            patch.border_bottom = Some(1.0);
            patch.border_left = Some(1.0);
            patch.border_color = Some(IssColor::rgba(20, 20, 26, 31));
            patch.border_radius = [Some(10.0); 4];
            patch.text_color = Some(IssColor::rgba(20, 20, 26, 255));
            true
        }
        _ => false,
    }
}

fn apply_base_token<T: StyleTarget>(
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
        "flex-col" => {
            style.set_flex_direction(FlexDirection::Col);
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
        "items-center" => {
            style.set_align_items(AlignItems::Center);
            return Ok(());
        }
        "items-end" => {
            style.set_align_items(AlignItems::End);
            return Ok(());
        }
        "justify-start" => {
            style.set_justify_content(JustifyContent::Start);
            return Ok(());
        }
        "justify-center" => {
            style.set_justify_content(JustifyContent::Center);
            return Ok(());
        }
        "justify-end" => {
            style.set_justify_content(JustifyContent::End);
            return Ok(());
        }
        "justify-between" => {
            style.set_justify_content(JustifyContent::Between);
            return Ok(());
        }
        "grow" | "flex-1" => {
            style.set_flex_grow();
            return Ok(());
        }
        "shrink-0" => {
            style.set_flex_shrink_zero();
            return Ok(());
        }
        "mx-auto" => {
            style.set_margin_x_auto();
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
        "font-sans" => {
            style.set_font_family(FontFamily::Sans);
            return Ok(());
        }
        "font-mono" => {
            style.set_font_family(FontFamily::Mono);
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
        "whitespace-nowrap" => {
            style.set_whitespace_nowrap();
            return Ok(());
        }
        "truncate" => {
            style.set_truncate();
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

    // Grid columns: grid-cols-1..6
    if let Some(rest) = token.strip_prefix("grid-cols-") {
        let cols: u8 = rest.parse().map_err(|_| ParseError::unknown(raw_token))?;
        if (1..=6).contains(&cols) {
            style.set_grid_cols(cols);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Positioning offsets & z-index: inset-*, inset-x-*, inset-y-*, top-*, right-*, bottom-*, left-*, z-*
    // Supports optional leading `-` for negative offsets (`-top-1`, `-right-1.5`, `-inset-2`).
    let (neg_offset, pos_tok) = match token.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, token),
    };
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

    // Padding: p-*, px-*, py-*, pt-*, pr-*, pb-*, pl-*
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

    // Margin: m-*, mx-*, my-*, mt-*, mr-*, mb-*, ml-*
    if let Some(rest) = token.strip_prefix("m-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(Some(v), Some(v), Some(v), Some(v), true);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("mx-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, Some(v), None, Some(v), true);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("my-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(Some(v), None, Some(v), None, false);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("mt-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(Some(v), None, None, None, false);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("mr-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, Some(v), None, None, true);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("mb-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, None, Some(v), None, false);
        return Ok(());
    }
    if let Some(rest) = token.strip_prefix("ml-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, None, None, Some(v), true);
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

    // Sizing: min-w-*, max-w-*, min-h-*, max-h-*, w-*, h-*, size-*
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

    // Background color: bg-*
    if let Some(rest) = token.strip_prefix("bg-") {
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

    // Per-side and uniform border widths & color: border-t/r/b/l/x/y-*, border-*
    if let Some(rest) = token.strip_prefix("border-t-") {
        if let Some(w) = parse_border_width(rest) {
            style.set_border_widths(Some(w), None, None, None);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(rest) = token.strip_prefix("border-r-") {
        if let Some(w) = parse_border_width(rest) {
            style.set_border_widths(None, Some(w), None, None);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(rest) = token.strip_prefix("border-b-") {
        if let Some(w) = parse_border_width(rest) {
            style.set_border_widths(None, None, Some(w), None);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(rest) = token.strip_prefix("border-l-") {
        if let Some(w) = parse_border_width(rest) {
            style.set_border_widths(None, None, None, Some(w));
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(rest) = token.strip_prefix("border-x-") {
        if let Some(w) = parse_border_width(rest) {
            style.set_border_widths(None, Some(w), None, Some(w));
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
    }
    if let Some(rest) = token.strip_prefix("border-y-") {
        if let Some(w) = parse_border_width(rest) {
            style.set_border_widths(Some(w), None, Some(w), None);
            return Ok(());
        }
        return Err(ParseError::unknown(raw_token));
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

    // Line-height: leading-*
    if let Some(rest) = token.strip_prefix("leading-") {
        let lh = parse_line_height(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_line_height(lh);
        return Ok(());
    }

    // Typography: text-* (size+paired line-height or color)
    if let Some(rest) = token.strip_prefix("text-") {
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

    // Shadows: shadow-*
    if let Some(rest) = token.strip_prefix("shadow-") {
        let sh = parse_shadow(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_shadow(sh);
        return Ok(());
    }

    Err(ParseError::unknown(raw_token))
}

/// Parses uniform and per-corner Tailwind radius classes into `[tl, tr, br, bl]` overrides.
fn parse_rounded_token(token: &str) -> Option<[Option<f32>; 4]> {
    match token {
        "rounded" => return Some([Some(6.0), Some(6.0), Some(6.0), Some(6.0)]),
        "rounded-t" => return Some([Some(6.0), Some(6.0), None, None]),
        "rounded-r" => return Some([None, Some(6.0), Some(6.0), None]),
        "rounded-b" => return Some([None, None, Some(6.0), Some(6.0)]),
        "rounded-l" => return Some([Some(6.0), None, None, Some(6.0)]),
        "rounded-tl" => return Some([Some(6.0), None, None, None]),
        "rounded-tr" => return Some([None, Some(6.0), None, None]),
        "rounded-br" => return Some([None, None, Some(6.0), None]),
        "rounded-bl" => return Some([None, None, None, Some(6.0)]),
        _ => {}
    }

    let rest = token.strip_prefix("rounded-")?;
    if let Some(r_tok) = rest.strip_prefix("tl-") {
        let r = parse_border_radius(r_tok)?;
        return Some([Some(r), None, None, None]);
    }
    if let Some(r_tok) = rest.strip_prefix("tr-") {
        let r = parse_border_radius(r_tok)?;
        return Some([None, Some(r), None, None]);
    }
    if let Some(r_tok) = rest.strip_prefix("br-") {
        let r = parse_border_radius(r_tok)?;
        return Some([None, None, Some(r), None]);
    }
    if let Some(r_tok) = rest.strip_prefix("bl-") {
        let r = parse_border_radius(r_tok)?;
        return Some([None, None, None, Some(r)]);
    }
    if let Some(r_tok) = rest.strip_prefix("t-") {
        let r = parse_border_radius(r_tok)?;
        return Some([Some(r), Some(r), None, None]);
    }
    if let Some(r_tok) = rest.strip_prefix("r-") {
        let r = parse_border_radius(r_tok)?;
        return Some([None, Some(r), Some(r), None]);
    }
    if let Some(r_tok) = rest.strip_prefix("b-") {
        let r = parse_border_radius(r_tok)?;
        return Some([None, None, Some(r), Some(r)]);
    }
    if let Some(r_tok) = rest.strip_prefix("l-") {
        let r = parse_border_radius(r_tok)?;
        return Some([Some(r), None, None, Some(r)]);
    }

    let r = parse_border_radius(rest)?;
    Some([Some(r), Some(r), Some(r), Some(r)])
}

/// Parses a signed positioning offset (`0`, `1.5`, `4`, `1/2`, `2/3`, `full`, `auto`, `[10px]`, `[-6px]`) with optional negation.
fn parse_signed_offset(token: &str, negated: bool) -> Option<IssOffset> {
    if !negated && token == "auto" {
        return Some(IssOffset::Auto);
    }
    if token == "full" {
        return Some(IssOffset::Fraction(if negated { -1 } else { 1 }, 1));
    }
    if let Some((n_str, d_str)) = token.split_once('/') {
        let n: i16 = n_str.parse().ok()?;
        let d: u16 = d_str.parse().ok()?;
        if n > 0 && d > 0 {
            return Some(IssOffset::Fraction(if negated { -n } else { n }, d));
        }
        return None;
    }
    if let Some(px) = parse_signed_arbitrary_px(token) {
        return Some(IssOffset::Px(if negated { -px } else { px }));
    }
    let px = parse_spacing_value(token)?;
    Some(IssOffset::Px(if negated { -px } else { px }))
}

fn parse_signed_arbitrary_px(token: &str) -> Option<f32> {
    let inner = token.strip_prefix('[')?.strip_suffix(']')?;
    let num_str = inner.strip_suffix("px")?;
    let v: f32 = num_str.parse().ok()?;
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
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

/// Parses a Tailwind spacing scale token or arbitrary `[Npx]` value into pixels (`1 = 4px`).
pub fn parse_spacing_value(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    let units: f32 = match token {
        "0" => 0.0,
        "0.5" => 0.5,
        "1" => 1.0,
        "1.5" => 1.5,
        "2" => 2.0,
        "2.5" => 2.5,
        "3" => 3.0,
        "3.5" => 3.5,
        "4" => 4.0,
        "5" => 5.0,
        "6" => 6.0,
        "7" => 7.0,
        "8" => 8.0,
        "9" => 9.0,
        "10" => 10.0,
        "11" => 11.0,
        "12" => 12.0,
        "14" => 14.0,
        "16" => 16.0,
        "20" => 20.0,
        "24" => 24.0,
        "28" => 28.0,
        "32" => 32.0,
        "36" => 36.0,
        "40" => 40.0,
        "44" => 44.0,
        "48" => 48.0,
        "52" => 52.0,
        "56" => 56.0,
        "60" => 60.0,
        "64" => 64.0,
        "72" => 72.0,
        "80" => 80.0,
        "96" => 96.0,
        _ => return None,
    };
    Some(units * 4.0)
}

fn parse_size_length(token: &str, allow_max_presets: bool) -> Option<IssLength> {
    match token {
        "full" => return Some(IssLength::Full),
        "auto" => return Some(IssLength::Auto),
        "1/2" => return Some(IssLength::Fraction(1, 2)),
        "1/3" => return Some(IssLength::Fraction(1, 3)),
        "2/3" => return Some(IssLength::Fraction(2, 3)),
        "1/4" => return Some(IssLength::Fraction(1, 4)),
        "3/4" => return Some(IssLength::Fraction(3, 4)),
        _ => {}
    }

    if allow_max_presets {
        let preset_px = match token {
            "none" => return Some(IssLength::Auto),
            "xs" => Some(320.0),
            "sm" => Some(384.0),
            "md" => Some(448.0),
            "lg" => Some(512.0),
            "xl" => Some(576.0),
            "2xl" => Some(672.0),
            "3xl" => Some(768.0),
            "4xl" => Some(896.0),
            "5xl" => Some(1024.0),
            "6xl" => Some(1152.0),
            "7xl" => Some(1280.0),
            _ => None,
        };
        if let Some(px) = preset_px {
            return Some(IssLength::Px(px));
        }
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
    match token {
        "0" => Some(0.0),
        "2" => Some(2.0),
        "4" => Some(4.0),
        "8" => Some(8.0),
        _ => None,
    }
}

fn parse_ring_width(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    match token {
        "0" => Some(0.0),
        "1" => Some(1.0),
        "2" => Some(2.0),
        "4" => Some(4.0),
        "8" => Some(8.0),
        _ => None,
    }
}

fn parse_border_radius(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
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
        "full" => Some(9999.0),
        _ => None,
    }
}

/// Returns `(font_size_px, paired_line_height_px)` per official Tailwind CSS v4 typography scale.
fn parse_font_size(token: &str) -> Option<(f32, Option<f32>)> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some((px, None));
    }
    match token {
        "xs" => Some((12.0, Some(16.0))),
        "sm" => Some((14.0, Some(20.0))),
        "base" => Some((16.0, Some(24.0))),
        "lg" => Some((18.0, Some(28.0))),
        "xl" => Some((20.0, Some(28.0))),
        "2xl" => Some((24.0, Some(32.0))),
        "3xl" => Some((30.0, Some(36.0))),
        _ => None,
    }
}

/// Parses Tailwind CSS v4 `leading-*` utilities.
fn parse_line_height(token: &str) -> Option<LineHeight> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(LineHeight::Absolute(px));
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
        "3" => Some(LineHeight::Absolute(12.0)),
        "4" => Some(LineHeight::Absolute(16.0)),
        "5" => Some(LineHeight::Absolute(20.0)),
        "6" => Some(LineHeight::Absolute(24.0)),
        "7" => Some(LineHeight::Absolute(28.0)),
        "8" => Some(LineHeight::Absolute(32.0)),
        "9" => Some(LineHeight::Absolute(36.0)),
        "10" => Some(LineHeight::Absolute(40.0)),
        _ => None,
    }
}

fn parse_shadow(token: &str) -> Option<ShadowPreset> {
    match token {
        "none" => Some(ShadowPreset::None),
        "xs" => Some(ShadowPreset::Xs),
        "sm" => Some(ShadowPreset::Sm),
        "md" => Some(ShadowPreset::Md),
        "lg" => Some(ShadowPreset::Lg),
        "xl" => Some(ShadowPreset::Xl),
        _ => None,
    }
}

fn parse_opacity(token: &str) -> Option<f32> {
    let pct: u8 = token.parse().ok()?;
    if pct <= 100 {
        Some((pct as f32) / 100.0)
    } else {
        None
    }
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
