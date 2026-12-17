//! Layout, flexbox, grid, positioning, spacing, and sizing utility parsers.

use super::typography::decode_tailwind_arbitrary_str;
use super::visual::{parse_bg_linear_dir, parse_conic_arbitrary, parse_css_angle_deg, parse_css_linear_dir_phrase, parse_radial_arbitrary, split_gradient_interp};
use crate::style::*;
use super::helpers::*;
use super::{ParseError, StyleSink};

pub(super) fn try_apply_layout_grid_prefix<T: StyleSink>(
    style: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<bool, ParseError> {
    // Aspect ratio: aspect-square, aspect-video, aspect-auto, aspect-<w>/<h>, aspect-[<value>]
    if let Some(rest) = token.strip_prefix("aspect-") {
        let ar = parse_aspect_ratio(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_aspect_ratio(ar);
        return Ok(true);
    }

    // Arbitrary object-position: object-[15%_85%], object-[50%_20px], object-[position:left_bottom]
    if let Some(inner) = token
        .strip_prefix("object-[")
        .and_then(|s| s.strip_suffix(']'))
    {
        let pos_inner = inner.strip_prefix("position:").unwrap_or(inner);
        let (x, y) = super::visual::parse_bg_position_arbitrary(pos_inner)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_object_position(Position2D::from_bg_coords(x, y));
        return Ok(true);
    }

    // Multi-column layout: columns-<N>, columns-3xs..7xl, columns-auto, columns-[<value>]
    if let Some(rest) = token.strip_prefix("columns-") {
        let cols = parse_columns(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_columns(cols);
        return Ok(true);
    }

    // Per-corner & uniform border radius: rounded, rounded-*, rounded-t/r/b/l/tl/tr/br/bl/s/e/ss/se/ee/es(-*)
    if token == "rounded" || token.starts_with("rounded-") {
        if let Some((corners, is_logical)) = super::visual::parse_rounded_token_logical(token) {
            if is_logical {
                style.set_border_radius_logical_corners(corners);
            } else {
                style.set_border_radius_corners(corners);
            }
            return Ok(true);
        }
        // Arbitrary elliptical or multi-value shorthand: `rounded-[56px/20px]`, `rounded-[64px_12px/28px_12px]`
        if let Some(inner) = token
            .strip_prefix("rounded-[")
            .and_then(|s| s.strip_suffix(']'))
        {
            let decoded = decode_tailwind_arbitrary_str(inner);
            if let Some([tl, tr, br, bl]) =
                super::spec_ast::parse_css_border_radius_shorthand(decoded.trim())
            {
                use crate::schema::PropValue;
                style.push_base_order(PropValue::BorderTopLeftRadius(tl), PropertyOrder::RADIUS_ALL);
                style.push_base_order(
                    PropValue::BorderTopRightRadius(tr),
                    PropertyOrder::RADIUS_ALL,
                );
                style.push_base_order(
                    PropValue::BorderBottomRightRadius(br),
                    PropertyOrder::RADIUS_ALL,
                );
                style.push_base_order(
                    PropValue::BorderBottomLeftRadius(bl),
                    PropertyOrder::RADIUS_ALL,
                );
                return Ok(true);
            }
        }
        return Err(ParseError::unknown(raw_token));
    }

    // Flex basis: basis-0..96, basis-px, basis-auto, basis-full, basis-<n>/<d>, basis-3xs..7xl, basis-[<len>]
    if let Some(rest) = token.strip_prefix("basis-") {
        let len = parse_flex_basis(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_flex_basis(len);
        return Ok(true);
    }

    // Flex shorthand: flex-<n>, flex-<n>/<d>, flex-[<value>]
    if let Some(rest) = token.strip_prefix("flex-") {
        let (g, s, b) = parse_flex_shorthand(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_flex_shorthand(g, s, b);
        return Ok(true);
    }

    // Flex grow: grow-0, grow-<n>, grow-[<n>]
    if let Some(rest) = token.strip_prefix("grow-") {
        let g = parse_nonneg_number_or_arbitrary(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_flex_grow(g);
        return Ok(true);
    }

    // Flex shrink: shrink-0, shrink-<n>, shrink-[<n>]
    if let Some(rest) = token.strip_prefix("shrink-") {
        let s = parse_nonneg_number_or_arbitrary(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_flex_shrink(s);
        return Ok(true);
    }

    // Grid template columns & rows: grid-cols-1..12, grid-cols-none, grid-cols-subgrid, grid-cols-[<tracks>]
    if let Some(rest) = token.strip_prefix("grid-cols-") {
        let spec = parse_grid_template_spec(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_template_columns_spec(spec);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("grid-rows-") {
        let spec = parse_grid_template_spec(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_template_rows_spec(spec);
        return Ok(true);
    }

    // Grid auto columns & auto rows arbitrary tracks: auto-cols-[<track>], auto-rows-[<track>]
    if let Some(rest) = token.strip_prefix("auto-cols-") {
        let inner = rest
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        // Tailwind encodes spaces as `_` inside arbitrary values (`minmax(0,_1fr)`).
        let track = parse_grid_track(&inner.replace('_', " "))
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_auto_columns(track);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("auto-rows-") {
        let inner = rest
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        // Tailwind encodes spaces as `_` inside arbitrary values (`minmax(0,_1fr)`).
        let track = parse_grid_track(&inner.replace('_', " "))
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_auto_rows(track);
        return Ok(true);
    }

    // Grid column & row spans and arbitrary placement: col-span-*, row-span-*, col-[...], row-[...]
    if let Some(rest) = token.strip_prefix("col-span-") {
        let n = parse_positive_u16_or_arbitrary(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_col(Some(GridLine::Span(n)), Some(GridLine::Span(n)));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("row-span-") {
        let n = parse_positive_u16_or_arbitrary(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_row(Some(GridLine::Span(n)), Some(GridLine::Span(n)));
        return Ok(true);
    }
    if let Some(inner) = token.strip_prefix("col-[").and_then(|s| s.strip_suffix(']')) {
        let (s, e) =
            parse_grid_line_pair(inner).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_col(s, e);
        return Ok(true);
    }
    if let Some(inner) = token.strip_prefix("row-[").and_then(|s| s.strip_suffix(']')) {
        let (s, e) =
            parse_grid_line_pair(inner).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_row(s, e);
        return Ok(true);
    }

    // Signed order, grid line start/end, positioning offsets & z-index
    // Supports optional leading `-` (`-order-1`, `-col-start-1`, `-top-1`, `-z-10`).
    Ok(false)
}

pub(super) fn try_apply_spacing_sizing_offset_prefix<T: StyleSink>(
    style: &mut T,
    token: &str,
    pos_tok: &str,
    neg_offset: bool,
    raw_token: &str,
) -> Result<bool, ParseError> {
    if let Some(rest) = pos_tok.strip_prefix("order-") {
        let ord = parse_order(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_order(ord);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("col-start-") {
        let line = parse_signed_grid_line(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_col(Some(line), None);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("col-end-") {
        let line = parse_signed_grid_line(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_col(None, Some(line));
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("row-start-") {
        let line = parse_signed_grid_line(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_row(Some(line), None);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("row-end-") {
        let line = parse_signed_grid_line(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_grid_row(None, Some(line));
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("inset-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(Some(v), Some(v), Some(v), Some(v));
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("top-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(Some(v), None, None, None);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("right-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(None, Some(v), None, None);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("bottom-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(None, None, Some(v), None);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("left-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pos(None, None, None, Some(v));
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("start-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_inset_inline_start(v);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("end-") {
        let v = parse_signed_offset(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_inset_inline_end(v);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("z-") {
        let z = parse_z_index(rest, neg_offset).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_z_index(z);
        return Ok(true);
    }

    // Signed tracking, underline-offset, indent, space-x/y, negative margins:
    if let Some(rest) = pos_tok.strip_prefix("tracking-") {
        let ls = super::typography::parse_letter_spacing(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_letter_spacing(ls);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("underline-offset-") {
        let uo = super::typography::parse_underline_offset(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_underline_offset(uo);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("indent-") {
        let px = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_text_indent(px);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("space-x-") {
        let px = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_space_x(px);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("space-y-") {
        let px = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_space_y(px);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("outline-offset-") {
        let px = parse_outline_offset(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_outline_offset(px);
        return Ok(true);
    }

    // Signed/unsigned gradients: bg-linear-*, -bg-linear-*, bg-gradient-to-*, bg-radial*, bg-conic*, -bg-conic-*
    if let Some(rest) = pos_tok
        .strip_prefix("bg-linear-")
        .or_else(|| (!neg_offset).then(|| token.strip_prefix("bg-gradient-")).flatten())
    {
        let (core, interp) = split_gradient_interp(rest)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        if !neg_offset
            && let Some(dir) = parse_bg_linear_dir(core) {
                style.set_bg_linear_dir(dir);
                if let Some(i) = interp {
                    style.set_bg_interp(i);
                }
                return Ok(true);
            }
        if let Some(inner) = core.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let decoded = decode_tailwind_arbitrary_str(inner);
            let trimmed = decoded.trim();
            if !neg_offset
                && let Some(dir) = parse_css_linear_dir_phrase(trimmed) {
                    style.set_bg_linear_dir(dir);
                    if let Some(i) = interp {
                        style.set_bg_interp(i);
                    }
                    return Ok(true);
                }
            if let Some(deg) = parse_css_angle_deg(trimmed) {
                style.set_bg_linear_angle(if neg_offset { -deg } else { deg });
                if let Some(i) = interp {
                    style.set_bg_interp(i);
                }
                return Ok(true);
            }
            return Err(ParseError::unknown(raw_token));
        }
        if let Some(deg) = parse_nonneg_decimal_token(core) {
            style.set_bg_linear_angle(if neg_offset { -deg } else { deg });
            if let Some(i) = interp {
                style.set_bg_interp(i);
            }
            return Ok(true);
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
            return Ok(true);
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
            return Ok(true);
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
            return Ok(true);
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
            return Ok(true);
        }
        if let Some(deg_str) = core.strip_prefix('-')
            && let Some(deg) = parse_nonneg_decimal_token(deg_str) {
                style.set_bg_conic(if neg_offset { -deg } else { deg });
                if let Some(i) = interp {
                    style.set_bg_interp(i);
                }
                return Ok(true);
            }
        return Err(ParseError::unknown(raw_token));
    }

    // Padding: p-*, px-*, py-*, pt-*, pr-*, pb-*, pl-*, ps-*, pe-*
    if let Some(rest) = token.strip_prefix("p-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(Some(v), Some(v), Some(v), Some(v));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("px-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(None, Some(v), None, Some(v));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("py-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(Some(v), None, Some(v), None);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("pt-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(Some(v), None, None, None);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("pr-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(None, Some(v), None, None);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("pb-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(None, None, Some(v), None);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("pl-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad(None, None, None, Some(v));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("ps-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad_logical(Some(v), None);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("pe-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_pad_logical(None, Some(v));
        return Ok(true);
    }

    // Margin (positive & negative, physical & logical):
    // m-*, mx-*, my-*, mt-*, mr-*, mb-*, ml-*, ms-*, me-*
    if let Some(rest) = pos_tok.strip_prefix("m-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(Some(v), Some(v), Some(v), Some(v), true);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("mx-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, Some(v), None, Some(v), true);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("my-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(Some(v), None, Some(v), None, false);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("mt-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(Some(v), None, None, None, false);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("mr-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, Some(v), None, None, true);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("mb-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, None, Some(v), None, false);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("ml-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin(None, None, None, Some(v), true);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("ms-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin_logical(Some(v), None, true);
        return Ok(true);
    }
    if let Some(rest) = pos_tok.strip_prefix("me-") {
        let v = parse_signed_spacing_value(rest, neg_offset)
            .ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_margin_logical(None, Some(v), true);
        return Ok(true);
    }

    // Gap: gap-x-*, gap-y-*, gap-*
    if let Some(rest) = token.strip_prefix("gap-x-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_gap(Some(v), None);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("gap-y-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_gap(None, Some(v));
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("gap-") {
        let v = parse_spacing_value(rest).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_gap(Some(v), Some(v));
        return Ok(true);
    }

    // Sizing (physical + logical):
    // min-w-*, max-w-*, min-h-*, max-h-*, w-*, h-*, size-*,
    // min-inline-*, max-inline-*, inline-*, min-block-*, max-block-*, block-*
    if let Some(rest) = token.strip_prefix("min-w-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_min_width(len);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("max-w-") {
        let len = parse_size_length(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_max_width(len);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("min-h-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_min_height(len);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("max-h-") {
        let len = parse_size_length(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_max_height(len);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("min-inline-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_min_inline_size(len);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("max-inline-") {
        let len = parse_size_length(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_max_inline_size(len);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("inline-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_inline_size(len);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("min-block-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_min_block_size(len);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("max-block-") {
        let len = parse_size_length(rest, true).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_max_block_size(len);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("block-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_block_size(len);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("w-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_width(len);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("h-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_height(len);
        return Ok(true);
    }
    if let Some(rest) = token.strip_prefix("size-") {
        let len = parse_size_length(rest, false).ok_or_else(|| ParseError::unknown(raw_token))?;
        style.set_size_shorthand(len);
        return Ok(true);
    }
    Ok(false)
}

/// Parses Tailwind CSS v4 `aspect-*` values (`square`, `video`, `auto`, `<w>/<h>`, `[<value>]`)
/// and CSS `[aspect-ratio:...]` values (including spaced `4 / 3`, `4_/_3`, and `auto 16/9`).
pub(super) fn parse_aspect_ratio(token: &str) -> Option<AspectRatio> {
    let raw_trimmed = token.trim();
    match raw_trimmed {
        "auto" => return Some(AspectRatio::Auto),
        "square" => return Some(AspectRatio::Ratio(1.0, 1.0)),
        "video" => return Some(AspectRatio::Ratio(16.0, 9.0)),
        _ => {}
    }

    let is_arbitrary = raw_trimmed.starts_with('[') && raw_trimmed.ends_with(']');
    let inner_raw = raw_trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(raw_trimmed);
    let decoded = decode_tailwind_arbitrary_str(inner_raw);
    let trimmed = decoded.trim();
    if trimmed.eq_ignore_ascii_case("auto") {
        return Some(AspectRatio::Auto);
    }
    // CSS Box Sizing L4 allows `auto <ratio>` or `<ratio> auto`; extract the numeric ratio part.
    let ratio_part = trimmed
        .strip_prefix("auto ")
        .or_else(|| trimmed.strip_suffix(" auto"))
        .unwrap_or(trimmed)
        .trim();

    if let Some((w_str, h_str)) = ratio_part.split_once('/') {
        let w: f32 = w_str.trim().parse().ok()?;
        let h: f32 = h_str.trim().parse().ok()?;
        if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 {
            return Some(AspectRatio::Ratio(w, h));
        }
        return None;
    }

    if is_arbitrary || raw_trimmed.contains('.') || raw_trimmed.bytes().all(|b| b.is_ascii_digit())
    {
        let v: f32 = ratio_part.parse().ok()?;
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
        let decoded = decode_tailwind_arbitrary_str(inner);
        return parse_css_columns_value(decoded.trim());
    }

    let n: u16 = token.parse().ok()?;
    if n >= 1 {
        Some(Columns::Count(n))
    } else {
        None
    }
}

/// Parses a CSS `columns` shorthand value (`auto`, `<count>`, `<width>`, `<count> <width>`, or `<width> <count>`).
pub(super) fn parse_css_columns_value(val: &str) -> Option<Columns> {
    let parts: Vec<&str> = val.split_whitespace().collect();
    if parts.is_empty() || parts.len() > 2 {
        return None;
    }
    let parse_width_px = |s: &str| -> Option<f32> {
        if let Some(px_str) = s.strip_suffix("px") {
            let px: f32 = px_str.parse().ok()?;
            return (px.is_finite() && px > 0.0).then_some(px);
        }
        if let Some(rem_str) = s.strip_suffix("rem") {
            let rem: f32 = rem_str.parse().ok()?;
            let px = rem * 16.0;
            return (px.is_finite() && px > 0.0).then_some(px);
        }
        if let Some(em_str) = s.strip_suffix("em") {
            let em: f32 = em_str.parse().ok()?;
            let px = em * 16.0;
            return (px.is_finite() && px > 0.0).then_some(px);
        }
        None
    };
    let parse_count = |s: &str| -> Option<u16> {
        let n: u16 = s.parse().ok()?;
        (n >= 1).then_some(n)
    };

    let mut count: Option<u16> = None;
    let mut width: Option<f32> = None;
    let mut auto_seen = false;
    for tok in parts {
        if tok.eq_ignore_ascii_case("auto") {
            auto_seen = true;
        } else if let Some(px) = parse_width_px(tok) {
            if width.is_some() {
                return None;
            }
            width = Some(px);
        } else {
            let n = parse_count(tok)?;
            if count.is_some() {
                return None;
            }
            count = Some(n);
        }
    }
    match (count, width) {
        (Some(n), Some(w)) => Some(Columns::CountAndWidth(n, w)),
        (Some(n), None) => Some(Columns::Count(n)),
        (None, Some(w)) => Some(Columns::Width(w)),
        (None, None) if auto_seen => Some(Columns::Auto),
        (None, None) => None,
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

pub(super) fn parse_positive_u16_or_arbitrary(token: &str) -> Option<u16> {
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

pub(super) fn parse_order(token: &str, negated: bool) -> Option<i32> {
    let inner = token
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(token);
    let v: i32 = inner.parse().ok()?;
    Some(super::cursor::sat_neg_i32(v, negated))
}

pub(super) fn parse_signed_grid_line(token: &str, negated: bool) -> Option<GridLine> {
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
    Some(GridLine::Line(super::cursor::sat_neg_i16(v, negated)))
}

pub(super) fn parse_grid_line_atom(atom: &str) -> Option<GridLine> {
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

pub(super) fn parse_grid_line_pair(inner: &str) -> Option<(Option<GridLine>, Option<GridLine>)> {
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
        // `grid-column: 2` is the shorthand `2 / auto`: the end line resets to `auto`.
        other => Some((Some(other), Some(GridLine::Auto))),
    }
}

pub(super) fn parse_flex_basis_arbitrary(inner: &str) -> Option<IssLength> {
    let s = inner.trim();
    if s == "auto" {
        return Some(IssLength::Auto);
    }
    if s == "0" {
        return Some(IssLength::Px(0.0));
    }
    if let Some(calc_len) = eval_css_calc_linear(s) {
        return Some(calc_len);
    }
    if let Some(px_str) = s.strip_suffix("px") {
        let v: f32 = px_str.parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(IssLength::Px(v));
    }
    if let Some(rem_str) = s.strip_suffix("rem") {
        let v: f32 = rem_str.parse().ok()?;
        let px = v * 16.0;
        return (px.is_finite() && px >= 0.0).then_some(IssLength::Px(px));
    }
    if let Some(em_str) = s.strip_suffix("em") {
        let v: f32 = em_str.parse().ok()?;
        let px = v * 16.0;
        return (px.is_finite() && px >= 0.0).then_some(IssLength::Px(px));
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
        let px = v * 16.0;
        return (px.is_finite() && px >= 0.0).then_some(GridTrackBound::Px(px));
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

pub(super) fn parse_grid_track(token: &str) -> Option<GridTrack> {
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
pub(super) fn split_top_level_tracks(s: &str) -> Vec<&str> {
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

/// Parses CSS Grid `grid-template-columns` / `grid-template-rows` into a lossless, unlimited-track
/// [`crate::values::GridTemplateSpec<crate::storage::OwnedStorage>`] supporting `none`, `subgrid`,
/// numeric `1..=12`, `repeat(auto-fit, ...)`, `repeat(auto-fill, ...)`, and arbitrary track lists.
pub(crate) fn parse_grid_template_spec(
    token: &str,
) -> Option<crate::values::GridTemplateSpec<crate::storage::OwnedStorage>> {
    use crate::values::{GridAutoRepeatKind, GridTemplateSpec};
    use std::sync::Arc;

    match token.trim() {
        "none" => return Some(GridTemplateSpec::None),
        "subgrid" => return Some(GridTemplateSpec::Subgrid),
        _ => {}
    }
    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let parts = split_top_level_tracks(inner);
        if parts.is_empty() {
            return None;
        }
        // Single `repeat(auto-fit, ...)` or `repeat(auto-fill, ...)` expression.
        if parts.len() == 1
            && let Some(rep_inner) = parts[0]
                .strip_prefix("repeat(")
                .and_then(|r| r.strip_suffix(')'))
            {
                let (count_str, track_str) = rep_inner.split_once(',')?;
                let c_trim = count_str.trim();
                let auto_kind = if c_trim.eq_ignore_ascii_case("auto-fit") {
                    Some(GridAutoRepeatKind::AutoFit)
                } else if c_trim.eq_ignore_ascii_case("auto-fill") {
                    Some(GridAutoRepeatKind::AutoFill)
                } else {
                    None
                };
                if let Some(kind) = auto_kind {
                    let cleaned = track_str.replace('_', " ");
                    let sub_parts = split_top_level_tracks(&cleaned);
                    if sub_parts.is_empty() {
                        return None;
                    }
                    let mut parsed_sub = Vec::with_capacity(sub_parts.len());
                    for sp in sub_parts {
                        let tr = parse_grid_track(sp)?;
                        parsed_sub.push(super::spec_ast::grid_track_to_spec(tr));
                    }
                    return Some(GridTemplateSpec::AutoRepeat {
                        kind,
                        tracks: Arc::from(parsed_sub),
                    });
                }
            }
        let mut out = Vec::with_capacity(parts.len());
        for part in parts {
            if let Some(rep_inner) = part
                .strip_prefix("repeat(")
                .and_then(|r| r.strip_suffix(')'))
            {
                let (count_str, track_str) = rep_inner.split_once(',')?;
                let count: usize = count_str.trim().parse().ok()?;
                if count == 0 || count > 256 {
                    return None;
                }
                let cleaned = track_str.replace('_', " ");
                let sub_parts = split_top_level_tracks(&cleaned);
                if sub_parts.is_empty() {
                    return None;
                }
                let mut parsed_sub = Vec::with_capacity(sub_parts.len());
                for sp in sub_parts {
                    parsed_sub.push(super::spec_ast::grid_track_to_spec(parse_grid_track(sp)?));
                }
                for _ in 0..count {
                    for tr in &parsed_sub {
                        out.push(tr.clone());
                    }
                }
            } else {
                let cleaned = part.replace('_', " ");
                out.push(super::spec_ast::grid_track_to_spec(parse_grid_track(
                    &cleaned,
                )?));
            }
        }
        if out.is_empty() {
            return None;
        }
        return Some(GridTemplateSpec::Tracks(Arc::from(out)));
    }

    let n: u16 = token.parse().ok()?;
    if (1..=12).contains(&n) {
        Some(GridTemplateSpec::RepeatEqual(n))
    } else {
        None
    }
}
