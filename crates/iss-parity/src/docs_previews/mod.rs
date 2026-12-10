//! Real build-time `iced_tiny_skia` documentation preview renderer for ISS.
//!
//! Renders every Hero showcase widget, Getting Started / Core Concept diagram,
//! multi-frame interactive utility comparison, and all 184 Tailwind CSS v4 utility
//! pages through the real `iss` + `iced_tiny_skia` headless renderer.

pub mod hero_concepts;
pub mod interactive;
pub mod landing;
pub mod studio_theme;
pub mod utilities_a;
pub mod utilities_b;
pub mod utilities_c;
pub mod utilities_d;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use iced::advanced::renderer;
use iced::{mouse, Font, Pixels, Rectangle, Size, Theme};
use iced_graphics::Viewport;
use iced_runtime::user_interface::{Cache, UserInterface};
use iss::{to_iced_color, IssColor};

use crate::fixtures::ParityNode;
use crate::harness::{ensure_pinned_fonts_loaded, write_png_rgba, RgbaImage};

/// Deep Royal Orchid dusk stage canvas color (`#111018`).
pub const STAGE_BG: IssColor = studio_theme::STUDIO_BG;

/// Specification for a single rendered documentation preview image.
pub struct PreviewSpec {
    /// Output basename without extension (e.g. `"hero-now-playing"`, `"util-padding"`).
    pub name: &'static str,
    /// Logical width in CSS pixels (rendered at `scale`x physical resolution).
    pub width: u32,
    /// Logical height in CSS pixels (rendered at `scale`x physical resolution).
    pub height: u32,
    /// Canvas background color.
    pub bg: IssColor,
    /// Whether `dark:` variants are active at the root viewport.
    pub is_dark: bool,
    /// Real ISS + Iced widget tree.
    pub root: ParityNode,
}

impl PreviewSpec {
    /// Standard utility preview card (`520x196` logical, rendered `@2x` -> `1040x392`).
    pub fn util(name: &'static str, root: ParityNode) -> Self {
        Self {
            name,
            width: 520,
            height: 196,
            bg: STAGE_BG,
            is_dark: true,
            root,
        }
    }

    /// Interactive single-frame utility preview (`520x188` logical, rendered `@2x` -> `1040x376`).
    pub fn frame(name: &'static str, root: ParityNode) -> Self {
        Self {
            name,
            width: 520,
            height: 188,
            bg: STAGE_BG,
            is_dark: true,
            root,
        }
    }

    /// Custom-sized preview spec.
    pub fn custom(name: &'static str, width: u32, height: u32, bg: IssColor, root: ParityNode) -> Self {
        Self {
            name,
            width,
            height,
            bg,
            is_dark: true,
            root,
        }
    }
}

/// Renders a [`ParityNode`] offscreen via `iced_tiny_skia` at `scale`x HiDPI resolution.
pub fn render_node_hidpi(
    node: &ParityNode,
    logical_width: u32,
    logical_height: u32,
    scale: u32,
    bg_color: IssColor,
    is_dark: bool,
) -> RgbaImage {
    ensure_pinned_fonts_loaded();

    let phys_w = logical_width * scale;
    let phys_h = logical_height * scale;
    let viewport = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale as f32);
    let mut renderer = iced_tiny_skia::Renderer::new(Font::with_name("Inter"), Pixels(16.0));

    let element = node.to_iced_with(logical_width as f32, is_dark);
    let mut ui = UserInterface::build(
        element,
        viewport.logical_size(),
        Cache::new(),
        &mut renderer,
    );
    let mut clipboard = iced::advanced::clipboard::Null;
    let mut messages = Vec::new();
    let _ = ui.update(
        &[iced::Event::Window(iced::window::Event::RedrawRequested(
            iced::time::Instant::now(),
        ))],
        mouse::Cursor::Unavailable,
        &mut renderer,
        &mut clipboard,
        &mut messages,
    );
    iss::with_render_scale(scale as f32, || {
        ui.draw(
            &mut renderer,
            &Theme::Dark,
            &renderer::Style::default(),
            mouse::Cursor::Unavailable,
        );
    });

    let mut pixmap = tiny_skia::Pixmap::new(phys_w, phys_h).expect("allocate tiny-skia pixmap");
    let mut clip_mask = tiny_skia::Mask::new(phys_w, phys_h).expect("allocate tiny-skia mask");
    let damage = Rectangle::with_size(viewport.logical_size());

    renderer.draw(
        &mut pixmap.as_mut(),
        &mut clip_mask,
        &viewport,
        &[damage],
        to_iced_color(bg_color),
    );

    let mut rgba = Vec::with_capacity((phys_w * phys_h * 4) as usize);
    for px in pixmap.data().chunks_exact(4) {
        let [b, g, r, a] = [px[0], px[1], px[2], px[3]];
        let (r, g, b) = if a == 0 {
            (0, 0, 0)
        } else if a == 255 {
            (r, g, b)
        } else {
            let af = f32::from(a) / 255.0;
            (
                (f32::from(r) / af).round().min(255.0) as u8,
                (f32::from(g) / af).round().min(255.0) as u8,
                (f32::from(b) / af).round().min(255.0) as u8,
            )
        };
        rgba.extend_from_slice(&[r, g, b, a]);
    }

    RgbaImage {
        width: phys_w,
        height: phys_h,
        data: rgba,
    }
}

/// Computes RGB pixel variance to guarantee no rendered preview is blank or solid-filled.
pub fn rgb_variance(img: &RgbaImage) -> f64 {
    let n = (img.width as usize) * (img.height as usize);
    if n == 0 {
        return 0.0;
    }
    let mut sum = [0.0_f64; 3];
    for px in img.data.chunks_exact(4) {
        sum[0] += f64::from(px[0]);
        sum[1] += f64::from(px[1]);
        sum[2] += f64::from(px[2]);
    }
    let mean = [sum[0] / n as f64, sum[1] / n as f64, sum[2] / n as f64];
    let mut var = 0.0_f64;
    for px in img.data.chunks_exact(4) {
        let dr = f64::from(px[0]) - mean[0];
        let dg = f64::from(px[1]) - mean[1];
        let db = f64::from(px[2]) - mean[2];
        var += dr * dr + dg * dg + db * db;
    }
    var / (n as f64 * 3.0)
}

/// Reusable helper: horizontal row of labeled comparison tiles over the Royal Orchid Dusk backdrop.
pub(crate) fn compare_row(tiles: Vec<(&'static str, ParityNode)>) -> ParityNode {
    studio_theme::studio_compare_row(tiles)
}

/// Collects every preview spec across Hero, Concepts, Interactive frames, and all 184 utilities.
pub fn all_preview_specs() -> Vec<PreviewSpec> {
    let mut specs = Vec::with_capacity(280);
    specs.extend(hero_concepts::specs());
    specs.extend(landing::specs());
    specs.extend(interactive::specs());
    specs.extend(utilities_a::specs());
    specs.extend(utilities_b::specs());
    specs.extend(utilities_c::specs());
    specs.extend(utilities_d::specs());
    specs
}

/// Renders all documentation previews into `out_dir` as optimized `.webp` (via Pillow) or `.png`.
pub fn render_all_to_dir(out_dir: &Path, scale: u32) -> usize {
    render_filtered_to_dir(out_dir, scale, None)
}

/// Renders documentation previews (optionally filtered by name prefix) into `out_dir` as `.webp`.
pub fn render_filtered_to_dir(out_dir: &Path, scale: u32, prefix: Option<&str>) -> usize {
    fs::create_dir_all(out_dir).expect("create renders output directory");

    let tmp_png_dir = std::env::temp_dir().join(format!("iss-docs-pngs-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_png_dir);
    fs::create_dir_all(&tmp_png_dir).expect("create temp png dir");

    let all_specs = all_preview_specs();

    // Ensure no duplicate output names across the entire catalog.
    let mut seen = std::collections::HashSet::with_capacity(all_specs.len());
    for spec in &all_specs {
        assert!(
            seen.insert(spec.name),
            "duplicate preview spec name: {}",
            spec.name
        );
    }

    let specs: Vec<PreviewSpec> = match prefix {
        Some(pfx) => all_specs
            .into_iter()
            .filter(|s| s.name.starts_with(pfx))
            .collect(),
        None => all_specs,
    };
    let total = specs.len();

    for (idx, spec) in specs.iter().enumerate() {
        let img = render_node_hidpi(
            &spec.root,
            spec.width,
            spec.height,
            scale,
            spec.bg,
            spec.is_dark,
        );
        let var = rgb_variance(&img);
        assert!(
            var > 2.0,
            "preview '{}' rendered blank/flat (rgb variance = {:.2})",
            spec.name,
            var
        );
        let png_path = tmp_png_dir.join(format!("{}.png", spec.name));
        write_png_rgba(&png_path, &img);
        if (idx + 1) % 40 == 0 || idx + 1 == total {
            println!("  rendered {}/{} previews ({})", idx + 1, total, spec.name);
        }
    }

    // Batch-convert PNGs to compact crisp WebP via Python Pillow.
    let py_script = r#"
import os, sys
from PIL import Image

src_dir, dst_dir = sys.argv[1], sys.argv[2]
count = 0
total_bytes = 0
for fname in sorted(os.listdir(src_dir)):
    if not fname.endswith(".png"):
        continue
    stem = fname[:-4]
    src = os.path.join(src_dir, fname)
    dst = os.path.join(dst_dir, stem + ".webp")
    with Image.open(src) as im:
        im.save(dst, format="WEBP", quality=95, method=6)
    total_bytes += os.path.getsize(dst)
    count += 1
print(f"Converted {count} WebP images ({total_bytes / 1024:.1f} KB total, avg {total_bytes / max(count,1) / 1024:.1f} KB)")
"#;

    let status = Command::new("python3")
        .arg("-c")
        .arg(py_script)
        .arg(&tmp_png_dir)
        .arg(out_dir)
        .status()
        .expect("invoke python3 Pillow for WebP conversion");
    assert!(status.success(), "Pillow WebP conversion failed");

    let _ = fs::remove_dir_all(&tmp_png_dir);
    total
}

/// Scans all `.mdx`/`.md` files under `docs_dir` and verifies 100% of `tw!("...")`
/// invocations parse cleanly via `iss_core::parse_classes`.
pub fn verify_mdx_tw_snippets(docs_dir: &Path) -> Result<(usize, usize), Vec<String>> {
    let mut files = Vec::new();
    collect_mdx_files(docs_dir, &mut files);
    files.sort();

    let mut checked = 0usize;
    let mut errors = Vec::new();

    for file in &files {
        let content = fs::read_to_string(file)
            .unwrap_or_else(|e| panic!("read {}: {e}", file.display()));
        let bytes = content.as_bytes();
        let mut i = 0usize;
        while i + 4 < bytes.len() {
            if &bytes[i..i + 4] == b"tw!(" {
                // Skip intentional error demonstration blocks marked `// compile-error` or `bg-banana-500`
                let line_start = content[..i].rfind('\n').map_or(0, |p| p + 1);
                let line_end = content[i..].find('\n').map_or(content.len(), |p| i + p);
                let line_slice = &content[line_start..line_end];
                if line_slice.contains("bg-banana-500") || line_slice.contains("compile_fail") {
                    i += 4;
                    continue;
                }
                // Find matching closing `)` taking quoted string literals into account.
                let mut j = i + 4;
                let mut depth = 1usize;
                let mut in_str = false;
                let mut escaped = false;
                let mut parts: Vec<String> = Vec::new();
                let mut cur = String::new();
                while j < bytes.len() && depth > 0 {
                    let ch = bytes[j] as char;
                    if in_str {
                        if escaped {
                            cur.push(ch);
                            escaped = false;
                        } else if ch == '\\' {
                            escaped = true;
                        } else if ch == '"' {
                            in_str = false;
                            parts.push(std::mem::take(&mut cur));
                        } else {
                            cur.push(ch);
                        }
                    } else if ch == '"' {
                        in_str = true;
                    } else if ch == '(' {
                        depth += 1;
                    } else if ch == ')' {
                        depth -= 1;
                    }
                    j += 1;
                }
                if !parts.is_empty() {
                    let combined = parts.join(" ");
                    let trimmed = combined.trim();
                    // Ignore placeholder doc templates containing `<...>` or `...`.
                    if !trimmed.is_empty() && !trimmed.contains('<') && !trimmed.contains("...") {
                        checked += 1;
                        if let Err(err) = iss_core::parse_classes(trimmed) {
                            errors.push(format!(
                                "{}: tw!({:?}) -> {}",
                                file.display(),
                                trimmed,
                                err
                            ));
                        }
                    }
                }
                i = j;
            } else {
                i += 1;
            }
        }
    }

    if errors.is_empty() {
        Ok((files.len(), checked))
    } else {
        Err(errors)
    }
}

fn collect_mdx_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_mdx_files(&p, out);
            } else if matches!(
                p.extension().and_then(|e| e.to_str()),
                Some("mdx" | "md")
            ) {
                out.push(p);
            }
        }
    }
}
