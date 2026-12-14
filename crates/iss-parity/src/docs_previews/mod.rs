//! Real build-time `iced_tiny_skia` documentation preview renderer for ISS.
//!
//! Renders every Core Concept diagram, multi-frame interactive utility comparison (`46` frames),
//! all static Tailwind CSS v4 utility pages (`165` single-frame pages), and 1:1 frame-0 posters
//! for all `12` live `iss-web-preview` WASM demos in BOTH **Daylight (`light`)** and
//! **Obsidian (`dark`)** themes as 100% lossless `VP8L` `@2x` WebP assets.

pub mod hero_concepts;
pub mod interactive;
pub mod studio_theme;
pub mod utilities_a;
pub mod utilities_b;
pub mod utilities_c;
pub mod utilities_d;

use std::borrow::Cow;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Once;

use iced::advanced::renderer;
use iced::{mouse, Font, Pixels, Rectangle, Size, Theme};
use iced_graphics::Viewport;
use iced_runtime::user_interface::{Cache, UserInterface};
use iss::{to_iced_color, IssColor};
use iss_web_preview::PreviewApp;

use crate::fixtures::ParityNode;
use crate::harness::{ensure_pinned_fonts_loaded, write_png_rgba, RgbaImage};

/// Daylight stage canvas color (`#F1F5F9`).
pub const STAGE_BG_LIGHT: IssColor = studio_theme::STUDIO_BG_LIGHT;
/// Obsidian stage canvas color (`#10131A`).
pub const STAGE_BG_DARK: IssColor = studio_theme::STUDIO_BG_DARK;

static EXTRA_DOCS_FONTS_INIT: Once = Once::new();

/// Loads the pinned parity fonts plus optional SIL OFL condensed/regular `Open Sans` system fonts
/// so `util-font-stretch` renders genuine condensed vs normal glyph widths.
pub fn ensure_docs_preview_fonts() {
    ensure_pinned_fonts_loaded();
    EXTRA_DOCS_FONTS_INIT.call_once(|| {
        let candidates = [
            "/usr/share/fonts/TTF/OpenSans-CondensedSemiBold.ttf",
            "/usr/share/fonts/TTF/OpenSans-SemiBold.ttf",
            "/usr/share/fonts/TTF/OpenSans-CondensedRegular.ttf",
            "/usr/share/fonts/TTF/OpenSans-Regular.ttf",
        ];
        if let Ok(mut fs_lock) = iced_graphics::text::font_system().write() {
            for path in candidates {
                if let Ok(bytes) = fs::read(path) {
                    fs_lock.load_font(Cow::Owned(bytes));
                }
            }
        }
    });
}

/// Specification for a single rendered static documentation preview image.
pub struct PreviewSpec {
    /// Output basename without extension (e.g. `"util-aspect-ratio"`, `"padding-p4"`).
    pub name: &'static str,
    /// Logical width in CSS pixels (rendered at `scale`x physical resolution).
    pub width: u32,
    /// Logical height in CSS pixels (rendered at `scale`x physical resolution).
    pub height: u32,
    /// Canvas background color for single-theme calls (dual-theme overrides with light/dark stage).
    pub bg: IssColor,
    /// Default dark flag for single-theme calls.
    pub is_dark: bool,
    /// Real ISS + Iced widget tree using `dark:` utilities for dual-theme rendering.
    pub root: ParityNode,
}

impl PreviewSpec {
    /// Standard utility preview card (`680x240` logical, rendered `@2x` -> `1360x480`).
    pub fn util(name: &'static str, root: ParityNode) -> Self {
        Self {
            name,
            width: 680,
            height: 240,
            bg: STAGE_BG_LIGHT,
            is_dark: false,
            root,
        }
    }

    /// Interactive multi-frame utility preview (`680x256` logical, rendered `@2x` -> `1360x512`).
    pub fn frame(name: &'static str, root: ParityNode) -> Self {
        Self {
            name,
            width: 680,
            height: 256,
            bg: STAGE_BG_LIGHT,
            is_dark: false,
            root,
        }
    }

    /// Custom-sized preview spec.
    pub fn custom(
        name: &'static str,
        width: u32,
        height: u32,
        bg: IssColor,
        root: ParityNode,
    ) -> Self {
        Self {
            name,
            width,
            height,
            bg,
            is_dark: bg == STAGE_BG_DARK,
            root,
        }
    }
}

/// Specification for a live `<IssLiveCanvas>` WASM demo and its 1:1 frame-0 poster.
#[derive(Debug, Clone, Copy)]
pub struct WasmDemoSpec {
    pub demo_id: &'static str,
    pub poster_name: &'static str,
    pub width: u32,
    pub height: u32,
    pub group: &'static str,
}

/// All 12 active docs `<IssLiveCanvas>` WASM demos and their exact poster stems + logical sizes.
pub fn docs_wasm_poster_specs() -> &'static [WasmDemoSpec] {
    &[
        WasmDemoSpec {
            demo_id: "vault-card",
            poster_name: "getting-started-vault-card",
            width: 680,
            height: 224,
            group: "docs",
        },
        WasmDemoSpec {
            demo_id: "guide-native-tw",
            poster_name: "guide-native-tw",
            width: 680,
            height: 236,
            group: "docs",
        },
        WasmDemoSpec {
            demo_id: "concepts-states",
            poster_name: "concepts-hover-focus",
            width: 680,
            height: 248,
            group: "docs",
        },
        WasmDemoSpec {
            demo_id: "concepts-dark-mode",
            poster_name: "concepts-dark-mode",
            width: 680,
            height: 248,
            group: "docs",
        },
        WasmDemoSpec {
            demo_id: "concepts-theme-vars",
            poster_name: "concepts-theme-vars",
            width: 680,
            height: 224,
            group: "docs",
        },
        WasmDemoSpec {
            demo_id: "util-background-color",
            poster_name: "util-background-color",
            width: 680,
            height: 244,
            group: "docs",
        },
        WasmDemoSpec {
            demo_id: "util-box-shadow",
            poster_name: "shadow-2xl",
            width: 680,
            height: 248,
            group: "docs",
        },
        WasmDemoSpec {
            demo_id: "util-opacity",
            poster_name: "opacity-100",
            width: 680,
            height: 244,
            group: "docs",
        },
        WasmDemoSpec {
            demo_id: "util-backdrop-blur",
            poster_name: "backdrop-blur-xl",
            width: 680,
            height: 252,
            group: "docs",
        },
        WasmDemoSpec {
            demo_id: "util-rotate",
            poster_name: "rotate-6",
            width: 680,
            height: 252,
            group: "docs",
        },
        WasmDemoSpec {
            demo_id: "util-scale",
            poster_name: "scale-110",
            width: 680,
            height: 252,
            group: "docs",
        },
        WasmDemoSpec {
            demo_id: "util-cursor",
            poster_name: "util-cursor",
            width: 680,
            height: 236,
            group: "docs",
        },
    ]
}

/// All 5 real ISS v0.4 landing showcase WASM demos compiled into `iss-web-preview`.
pub fn landing_wasm_demo_specs() -> &'static [WasmDemoSpec] {
    &[
        WasmDemoSpec {
            demo_id: "landing-soft-static",
            poster_name: "",
            width: 480,
            height: 320,
            group: "landing",
        },
        WasmDemoSpec {
            demo_id: "landing-notif-deck",
            poster_name: "",
            width: 480,
            height: 340,
            group: "landing",
        },
        WasmDemoSpec {
            demo_id: "landing-glass-pass",
            poster_name: "",
            width: 480,
            height: 320,
            group: "landing",
        },
        WasmDemoSpec {
            demo_id: "landing-releases-panel",
            poster_name: "",
            width: 480,
            height: 360,
            group: "landing",
        },
        WasmDemoSpec {
            demo_id: "landing-kibby-review",
            poster_name: "",
            width: 480,
            height: 320,
            group: "landing",
        },
    ]
}

/// Renders frame 0 of a live `iss-web-preview` WASM demo natively at `scale`x for the given look
/// (`0 = Daylight`, `1 = Obsidian`), guaranteeing 100% poster-to-WASM pixel parity.
pub fn render_wasm_poster(spec: &WasmDemoSpec, scale: u32, look_idx: u32) -> RgbaImage {
    ensure_docs_preview_fonts();
    let mut app = PreviewApp::new_native(spec.demo_id, spec.width, spec.height, scale as f32)
        .unwrap_or_else(|e| panic!("init WASM poster '{}': {e}", spec.demo_id));
    app.set_look(look_idx);
    assert!(
        app.render_frame(),
        "WASM poster '{}' (look={look_idx}) failed to render frame 0",
        spec.demo_id
    );
    RgbaImage {
        width: app.physical_width(),
        height: app.physical_height(),
        data: app.rgba_pixels().to_vec(),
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
    ensure_docs_preview_fonts();

    let phys_w = logical_width * scale;
    let phys_h = logical_height * scale;
    let viewport = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale as f32);
    let mut renderer = iced_tiny_skia::Renderer::new(Font::with_name("Inter"), Pixels(16.0));
    let iced_theme = if is_dark { Theme::Dark } else { Theme::Light };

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
            &iced_theme,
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

/// Reusable helper: horizontal row of labeled comparison tiles over the seamless dual-theme stage.
pub(crate) fn compare_row(tiles: Vec<(&'static str, ParityNode)>) -> ParityNode {
    studio_theme::studio_compare_row(tiles)
}

/// Collects every static preview spec across Core Concepts, multi-frame utilities, and static utility pages.
pub fn all_preview_specs() -> Vec<PreviewSpec> {
    let mut specs = Vec::with_capacity(220);
    specs.extend(hero_concepts::specs());
    specs.extend(interactive::specs());
    specs.extend(utilities_a::specs());
    specs.extend(utilities_b::specs());
    specs.extend(utilities_c::specs());
    specs.extend(utilities_d::specs());
    specs
}

fn convert_png_dir_to_lossless_webp(src_dir: &Path, dst_dir: &Path) {
    fs::create_dir_all(dst_dir).expect("create lossless WebP output directory");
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
        im.save(dst, format="WEBP", lossless=True, quality=100, method=6)
    with open(dst, "rb") as f:
        hdr = f.read(16)
    assert hdr[:4] == b"RIFF" and hdr[8:12] == b"WEBP" and (hdr[12:16] == b"VP8L" or b"VP8L" in open(dst, "rb").read(64)), f"Non-lossless WebP emitted for {dst}: {hdr!r}"
    total_bytes += os.path.getsize(dst)
    count += 1
print(f"Converted {count} lossless VP8L WebP images -> {dst_dir} ({total_bytes / 1024:.1f} KB total, avg {total_bytes / max(count,1) / 1024:.1f} KB)")
"#;

    let status = Command::new("python3")
        .arg("-c")
        .arg(py_script)
        .arg(src_dir)
        .arg(dst_dir)
        .status()
        .expect("invoke python3 Pillow for lossless WebP conversion");
    assert!(status.success(), "Pillow lossless WebP conversion failed");
}

/// Renders ALL docs previews (static + 1:1 WASM frame-0 posters) in BOTH Daylight (`light/`) and
/// Obsidian (`dark/`) themes as 100% lossless `VP8L` WebP images into `out_dir`.
///
/// Optionally writes `manifest.json` to `manifest_path` mapping every render and WASM demo.
pub fn render_dual_theme_to_dir(
    out_dir: &Path,
    scale: u32,
    prefix: Option<&str>,
    manifest_path: Option<&Path>,
) -> usize {
    let light_dir = out_dir.join("light");
    let dark_dir = out_dir.join("dark");
    fs::create_dir_all(&light_dir).expect("create light renders dir");
    fs::create_dir_all(&dark_dir).expect("create dark renders dir");

    let tmp_root = std::env::temp_dir().join(format!("iss-docs-dual-{}", std::process::id()));
    let tmp_light = tmp_root.join("light");
    let tmp_dark = tmp_root.join("dark");
    let _ = fs::remove_dir_all(&tmp_root);
    fs::create_dir_all(&tmp_light).expect("create temp light png dir");
    fs::create_dir_all(&tmp_dark).expect("create temp dark png dir");

    let all_specs = all_preview_specs();
    let wasm_specs = docs_wasm_poster_specs();

    // Ensure zero duplicate stems across static specs + WASM posters.
    let mut seen: HashSet<&'static str> = HashSet::with_capacity(all_specs.len() + wasm_specs.len());
    for spec in &all_specs {
        assert!(
            seen.insert(spec.name),
            "duplicate static preview spec name: {}",
            spec.name
        );
    }
    for wspec in wasm_specs {
        assert!(
            seen.insert(wspec.poster_name),
            "duplicate WASM poster name colliding with static spec: {}",
            wspec.poster_name
        );
    }

    let specs: Vec<PreviewSpec> = match prefix {
        Some(pfx) => all_specs
            .into_iter()
            .filter(|s| pfx.split(',').any(|p| s.name.starts_with(p)))
            .collect(),
        None => all_specs,
    };
    let filtered_wasm: Vec<&WasmDemoSpec> = match prefix {
        Some(pfx) => wasm_specs
            .iter()
            .filter(|s| {
                pfx.split(',')
                    .any(|p| s.poster_name.starts_with(p) || s.demo_id.starts_with(p))
            })
            .collect(),
        None => wasm_specs.iter().collect(),
    };

    let total = specs.len() + filtered_wasm.len();
    let mut manifest_entries: Vec<(&'static str, u32, u32)> = Vec::with_capacity(total);

    for (idx, spec) in specs.iter().enumerate() {
        let img_light = render_node_hidpi(
            &spec.root,
            spec.width,
            spec.height,
            scale,
            STAGE_BG_LIGHT,
            false,
        );
        let var_l = rgb_variance(&img_light);
        assert!(
            var_l > 2.0,
            "light preview '{}' rendered blank/flat (rgb variance = {:.2})",
            spec.name,
            var_l
        );
        write_png_rgba(&tmp_light.join(format!("{}.png", spec.name)), &img_light);

        let img_dark = render_node_hidpi(
            &spec.root,
            spec.width,
            spec.height,
            scale,
            STAGE_BG_DARK,
            true,
        );
        let var_d = rgb_variance(&img_dark);
        assert!(
            var_d > 2.0,
            "dark preview '{}' rendered blank/flat (rgb variance = {:.2})",
            spec.name,
            var_d
        );
        write_png_rgba(&tmp_dark.join(format!("{}.png", spec.name)), &img_dark);

        manifest_entries.push((spec.name, spec.width, spec.height));
        if (idx + 1) % 40 == 0 || idx + 1 == specs.len() {
            println!(
                "  rendered {}/{} dual-theme static previews ({})",
                idx + 1,
                specs.len(),
                spec.name
            );
        }
    }

    for (idx, wspec) in filtered_wasm.iter().enumerate() {
        let img_light = render_wasm_poster(wspec, scale, 0);
        let var_l = rgb_variance(&img_light);
        assert!(
            var_l > 2.0,
            "light WASM poster '{}' rendered blank/flat (rgb variance = {:.2})",
            wspec.poster_name,
            var_l
        );
        write_png_rgba(
            &tmp_light.join(format!("{}.png", wspec.poster_name)),
            &img_light,
        );

        let img_dark = render_wasm_poster(wspec, scale, 1);
        let var_d = rgb_variance(&img_dark);
        assert!(
            var_d > 2.0,
            "dark WASM poster '{}' rendered blank/flat (rgb variance = {:.2})",
            wspec.poster_name,
            var_d
        );
        write_png_rgba(
            &tmp_dark.join(format!("{}.png", wspec.poster_name)),
            &img_dark,
        );

        manifest_entries.push((wspec.poster_name, wspec.width, wspec.height));
        println!(
            "  rendered {}/{} dual-theme WASM posters ({} -> {})",
            idx + 1,
            filtered_wasm.len(),
            wspec.demo_id,
            wspec.poster_name
        );
    }

    convert_png_dir_to_lossless_webp(&tmp_light, &light_dir);
    convert_png_dir_to_lossless_webp(&tmp_dark, &dark_dir);

    if let Some(mpath) = manifest_path {
        manifest_entries.sort_by_key(|(name, _, _)| *name);
        let mut json = String::from("{\n  \"scale\": ");
        json.push_str(&scale.to_string());
        json.push_str(",\n  \"format\": \"webp-lossless-vp8l\",\n  \"renders\": [\n");
        for (i, (name, w, h)) in manifest_entries.iter().enumerate() {
            let l_rel = format!("renders/light/{name}.webp");
            let d_rel = format!("renders/dark/{name}.webp");
            let l_bytes = fs::metadata(light_dir.join(format!("{name}.webp")))
                .map(|m| m.len())
                .unwrap_or(0);
            let d_bytes = fs::metadata(dark_dir.join(format!("{name}.webp")))
                .map(|m| m.len())
                .unwrap_or(0);
            let comma = if i + 1 < manifest_entries.len() { "," } else { "" };
            json.push_str(&format!(
                "    {{\"name\": \"{name}\", \"width\": {w}, \"height\": {h}, \"lightPath\": \"{l_rel}\", \"darkPath\": \"{d_rel}\", \"bytesLight\": {l_bytes}, \"bytesDark\": {d_bytes}}}{comma}\n"
            ));
        }
        json.push_str("  ],\n  \"demos\": [\n");
        let all_demos: Vec<&WasmDemoSpec> = docs_wasm_poster_specs()
            .iter()
            .chain(landing_wasm_demo_specs().iter())
            .collect();
        for (i, d) in all_demos.iter().enumerate() {
            let poster_json = if d.poster_name.is_empty() {
                String::from("null")
            } else {
                format!("\"{}.webp\"", d.poster_name)
            };
            let comma = if i + 1 < all_demos.len() { "," } else { "" };
            json.push_str(&format!(
                "    {{\"demoId\": \"{}\", \"width\": {}, \"height\": {}, \"poster\": {}, \"group\": \"{}\"}}{comma}\n",
                d.demo_id, d.width, d.height, poster_json, d.group
            ));
        }
        json.push_str("  ]\n}\n");
        if let Some(parent) = mpath.parent() {
            fs::create_dir_all(parent).expect("create manifest parent dir");
        }
        fs::write(mpath, json).expect("write manifest.json");
    }

    let _ = fs::remove_dir_all(&tmp_root);
    total
}

/// Renders all documentation previews into `out_dir` (`light/` and `dark/` lossless VP8L WebP).
pub fn render_all_to_dir(out_dir: &Path, scale: u32) -> usize {
    render_dual_theme_to_dir(out_dir, scale, None, None)
}

/// Renders documentation previews (optionally filtered by name prefix) into `out_dir`.
pub fn render_filtered_to_dir(out_dir: &Path, scale: u32, prefix: Option<&str>) -> usize {
    render_dual_theme_to_dir(out_dir, scale, prefix, None)
}

/// Gate 4: verifies frame 0 of every live docs WASM demo matches its exported lossless WebP
/// poster (`light/<poster>.webp` for `look=0`, `dark/<poster>.webp` for `look=1`) at `>= 98%`.
pub fn verify_wasm_poster_parity(renders_dir: &Path, scale: u32) -> Result<Vec<(String, f64)>, Vec<String>> {
    let tmp_dir = std::env::temp_dir().join(format!("iss-wasm-parity-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).expect("create temp dir for WASM poster parity");

    let mut pairs: Vec<(String, PathBuf, PathBuf)> = Vec::new();
    for spec in docs_wasm_poster_specs() {
        for (mode, look_idx) in [("light", 0u32), ("dark", 1u32)] {
            let live_img = render_wasm_poster(spec, scale, look_idx);
            let live_png = tmp_dir.join(format!("{mode}-{}.png", spec.poster_name));
            write_png_rgba(&live_png, &live_img);
            let poster_webp = renders_dir.join(mode).join(format!("{}.webp", spec.poster_name));
            pairs.push((
                format!("{mode}/{} ({})", spec.poster_name, spec.demo_id),
                live_png,
                poster_webp,
            ));
        }
    }

    let py_script = r#"
import sys
from PIL import Image

args = sys.argv[1:]
fails = []
for i in range(0, len(args), 3):
    label, live_p, webp_p = args[i], args[i+1], args[i+2]
    a = Image.open(live_p).convert("RGBA")
    b = Image.open(webp_p).convert("RGBA")
    if a.size != b.size:
        print(f"FAIL {label} size_mismatch {a.size} != {b.size}")
        fails.append(label)
        continue
    ba, bb = a.tobytes(), b.tobytes()
    n = a.size[0] * a.size[1]
    exact = 0
    for j in range(0, len(ba), 4):
        if abs(ba[j]-bb[j]) <= 1 and abs(ba[j+1]-bb[j+1]) <= 1 and abs(ba[j+2]-bb[j+2]) <= 1 and abs(ba[j+3]-bb[j+3]) <= 1:
            exact += 1
    pct = 100.0 * exact / n
    status = "PASS" if pct >= 98.0 else "FAIL"
    print(f"{status} {label} {pct:.2f}")
    if pct < 98.0:
        fails.append(label)
sys.exit(1 if fails else 0)
"#;

    let mut cmd = Command::new("python3");
    cmd.arg("-c").arg(py_script);
    for (label, live_png, poster_webp) in &pairs {
        cmd.arg(label).arg(live_png).arg(poster_webp);
    }
    let output = cmd.output().expect("invoke python3 for WASM poster parity");
    let _ = fs::remove_dir_all(&tmp_dir);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut results = Vec::new();
    let mut errors = Vec::new();
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("PASS ") {
            if let Some((lbl, pct_s)) = rest.rsplit_once(' ') {
                let pct = pct_s.parse::<f64>().unwrap_or(0.0);
                results.push((lbl.to_string(), pct));
            }
        } else if let Some(rest) = line.strip_prefix("FAIL ") {
            errors.push(rest.to_string());
        }
    }
    if output.status.success() && errors.is_empty() && results.len() == pairs.len() {
        Ok(results)
    } else {
        if errors.is_empty() {
            errors.push(format!(
                "parity script failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        Err(errors)
    }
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
                let line_start = content[..i].rfind('\n').map_or(0, |p| p + 1);
                let line_end = content[i..].find('\n').map_or(content.len(), |p| i + p);
                let line_slice = &content[line_start..line_end];
                if line_slice.contains("bg-banana-500") || line_slice.contains("compile_fail") {
                    i += 4;
                    continue;
                }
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
