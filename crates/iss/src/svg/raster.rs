//! Software `tiny-skia` rasterization and LRU caching for [`SvgScene`].

use iced::widget::image as widget_image;
use iced::Color;

use super::path::build_shape_path;
use super::{
    color_to_rgba8, CachedSvgEntry, SvgCacheKey, SvgFillRule,
    SvgLineCap, SvgLineJoin, SvgScene, SvgShape, MAX_SVG_CACHE_ENTRIES, SVG_RASTER_CACHE,
};


#[cfg(feature = "tiny-skia")]
pub(super) fn rasterize_svg_scene_cached(
    scene: &SvgScene,
    scene_hash: u64,
    width_px: u32,
    height_px: u32,
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
) -> Option<widget_image::Handle> {
    if width_px == 0 || height_px == 0 {
        return None;
    }
    let eff_sw = if stroke.is_some() && stroke_width > 0.0 {
        stroke_width
    } else {
        0.0
    };
    let key = SvgCacheKey {
        w_px: width_px,
        h_px: height_px,
        fill_rgba: fill.map(color_to_rgba8),
        stroke_rgba: stroke.filter(|_| eff_sw > 0.0).map(color_to_rgba8),
        stroke_width_bits: if eff_sw == 0.0 { 0 } else { eff_sw.to_bits() },
        scene_hash,
    };

    SVG_RASTER_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(pos) = cache.iter().position(|e| e.key == key) {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            return Some(cache[last].handle.clone());
        }

        let handle = rasterize_svg_scene(scene, width_px, height_px, fill, stroke, stroke_width)?;
        if cache.len() >= MAX_SVG_CACHE_ENTRIES {
            cache.remove(0);
        }
        cache.push(CachedSvgEntry {
            key,
            handle: handle.clone(),
        });
        Some(handle)
    })
}

#[cfg(feature = "tiny-skia")]
pub(super) fn rasterize_svg_scene(
    scene: &SvgScene,
    width_px: u32,
    height_px: u32,
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
) -> Option<widget_image::Handle> {
    if width_px == 0 || height_px == 0 {
        return None;
    }
    let mut pixmap = tiny_skia::Pixmap::new(width_px, height_px)?;
    let (vx, vy, vw, vh) = scene.view_box;
    if vw <= 1e-6 || vh <= 1e-6 {
        return None;
    }

    // Standard SVG preserveAspectRatio="xMidYMid meet" transform.
    let sx = (width_px as f32) / vw;
    let sy = (height_px as f32) / vh;
    let scale = sx.min(sy);
    let tx = ((width_px as f32) - vw * scale) * 0.5 - vx * scale;
    let ty = ((height_px as f32) - vh * scale) * 0.5 - vy * scale;
    let ts = tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, tx, ty);

    let fill_rule = match scene.fill_rule {
        SvgFillRule::NonZero => tiny_skia::FillRule::Winding,
        SvgFillRule::EvenOdd => tiny_skia::FillRule::EvenOdd,
    };
    let line_cap = match scene.line_cap {
        SvgLineCap::Butt => tiny_skia::LineCap::Butt,
        SvgLineCap::Round => tiny_skia::LineCap::Round,
        SvgLineCap::Square => tiny_skia::LineCap::Square,
    };
    let line_join = match scene.line_join {
        SvgLineJoin::Miter => tiny_skia::LineJoin::Miter,
        SvgLineJoin::Round => tiny_skia::LineJoin::Round,
        SvgLineJoin::Bevel => tiny_skia::LineJoin::Bevel,
    };

    let fill_paint = fill.map(|c| {
        let mut p = tiny_skia::Paint {
            anti_alias: true,
            ..Default::default()
        };
        p.set_color_rgba8(
            (c.r * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.g * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.b * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.a * 255.0).round().clamp(0.0, 255.0) as u8,
        );
        p
    });

    let stroke_paint = stroke.filter(|_| stroke_width > 0.0).map(|c| {
        let mut p = tiny_skia::Paint {
            anti_alias: true,
            ..Default::default()
        };
        p.set_color_rgba8(
            (c.r * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.g * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.b * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.a * 255.0).round().clamp(0.0, 255.0) as u8,
        );
        p
    });

    let ts_stroke = tiny_skia::Stroke {
        width: stroke_width,
        line_cap,
        line_join,
        miter_limit: 4.0,
        dash: None,
    };

    for shape in &scene.shapes {
        let Some(path) = build_shape_path(shape) else {
            continue;
        };
        if let Some(fp) = &fill_paint {
            if !matches!(shape, SvgShape::Line { .. }) {
                pixmap.fill_path(&path, fp, fill_rule, ts, None);
            }
        }
        if let Some(sp) = &stroke_paint {
            pixmap.stroke_path(&path, sp, &ts_stroke, ts, None);
        }
    }

    // Un-premultiply tiny-skia RGBA to straight RGBA8 for `widget_image::Handle::from_rgba`.
    let mut rgba = Vec::with_capacity((width_px * height_px * 4) as usize);
    for px in pixmap.data().chunks_exact(4) {
        let [r, g, b, a] = [px[0], px[1], px[2], px[3]];
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            rgba.extend_from_slice(&[r, g, b, 255]);
        } else {
            let af = f32::from(a) / 255.0;
            rgba.push((f32::from(r) / af).round().min(255.0) as u8);
            rgba.push((f32::from(g) / af).round().min(255.0) as u8);
            rgba.push((f32::from(b) / af).round().min(255.0) as u8);
            rgba.push(a);
        }
    }

    Some(widget_image::Handle::from_rgba(width_px, height_px, rgba))
}
