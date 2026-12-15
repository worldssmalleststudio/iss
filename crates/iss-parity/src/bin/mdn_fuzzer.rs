//! Incremental CLI runner for the Continuous MDN CSS -> ISS v0.4 Visual Parity Fuzzer.
//!
//! Batches all Chromium Tailwind CSS v4 renders into ONE short headless Chromium CDP run
//! (`tools/mdn_batch_shot.mjs`), compares against BOTH `iced_wgpu` and `iced_tiny_skia`,
//! records exact `iss_core::parse_classes` rejections, composes crisp 3-panel labeled
//! comparison PNGs (`Chromium Tailwind v4 | ISS Native wgpu | Diff x4`) for every failing case,
//! and optionally exports individual CRT layers (`chromium.png`, `iss_wgpu.png`, `iss_skia.png`,
//! `diff_x4.png`, and `<id>-diff.png`) via `--export-layers <dir>`.
//!
//! Usage:
//!   cargo run -p iss-parity --features web-colors --bin mdn_fuzzer -- \
//!     --wave 1 --diff-dir <path> --wave-sheet <path> --export-layers <dir>

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use iss_parity::harness::{
    read_png_rgba, render_iced_element_sized, render_iced_wgpu_element_sized, write_png_rgba,
    RgbaImage, INTER_BOLD_BYTES, INTER_MEDIUM_BYTES, INTER_REGULAR_BYTES, INTER_SEMIBOLD_BYTES,
    MONO_BOLD_BYTES, MONO_ITALIC_BYTES, MONO_REGULAR_BYTES, SERIF_BOLD_BYTES, SERIF_ITALIC_BYTES,
    SERIF_REGULAR_BYTES,
};
use iss_parity::mdn_fuzzer::{
    all_scenes, compute_diff_stats, DiffStats, FuzzScene, PASS_MAX_MAE, PASS_MIN_TOL16_PCT,
};

fn extract_panic_line(stderr: &str) -> String {
    let lines: Vec<&str> = stderr.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        if line.contains("panicked at ") {
            if let Some(next) = lines.get(i + 1) {
                return format!("{} | {}", line.trim(), next.trim());
            }
            return line.trim().to_owned();
        }
    }
    stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("subprocess exited abnormally")
        .trim()
        .to_owned()
}

fn render_backend_isolated(
    backend: &str,
    scene: &FuzzScene,
    out_png: &Path,
) -> Result<RgbaImage, String> {
    let exe = std::env::current_exe().expect("resolve mdn_fuzzer executable");
    let output = Command::new(exe)
        .arg("--render-backend")
        .arg(backend)
        .arg(scene.id)
        .arg(out_png)
        .output()
        .expect("spawn isolated ISS backend renderer");
    if output.status.success() && out_png.is_file() {
        Ok(read_png_rgba(out_png))
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(extract_panic_line(&stderr))
    }
}

fn blank_panic_image(width: u32, height: u32) -> RgbaImage {
    let mut data = vec![0u8; (width * height * 4) as usize];
    for px in data.chunks_exact_mut(4) {
        px[0] = 48;
        px[1] = 12;
        px[2] = 16;
        px[3] = 255;
    }
    RgbaImage {
        width,
        height,
        data,
    }
}

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new() -> Self {
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("iss-mdn-fuzzer-{pid}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir for mdn_fuzzer");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root two levels above crates/iss-parity")
        .to_path_buf()
}

fn resolve_browser(explicit: Option<&str>) -> String {
    if let Some(b) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
        return b.to_owned();
    }
    if let Ok(env_b) = std::env::var("ISS_HEADLESS_BROWSER") {
        let trimmed = env_b.trim();
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }

    // Prefer Playwright's cached Chromium binary when present on Linux.
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        let pw_root = home.join(".cache").join("ms-playwright");
        if let Ok(entries) = fs::read_dir(&pw_root) {
            let mut candidates: Vec<PathBuf> = entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("chromium-"))
                })
                .map(|p| p.join("chrome-linux64").join("chrome"))
                .filter(|p| p.is_file())
                .collect();
            candidates.sort();
            if let Some(best) = candidates.pop() {
                return best.to_string_lossy().into_owned();
            }
        }
    }

    const NAMES: &[&str] = &[
        "chromium",
        "chromium-browser",
        "google-chrome",
        "google-chrome-stable",
        "brave",
        "helium-browser",
    ];
    if let Some(path_os) = std::env::var_os("PATH") {
        for name in NAMES {
            for dir in std::env::split_paths(&path_os) {
                let c = dir.join(name);
                if c.is_file() {
                    return c.to_string_lossy().into_owned();
                }
            }
        }
    }
    String::from("chromium")
}

fn write_pinned_fonts(dir: &Path) {
    let files: &[(&str, &[u8])] = &[
        ("Inter-Regular.otf", INTER_REGULAR_BYTES),
        ("Inter-Medium.otf", INTER_MEDIUM_BYTES),
        ("Inter-SemiBold.otf", INTER_SEMIBOLD_BYTES),
        ("Inter-Bold.otf", INTER_BOLD_BYTES),
        ("LiberationMono-Regular.ttf", MONO_REGULAR_BYTES),
        ("LiberationMono-Bold.ttf", MONO_BOLD_BYTES),
        ("LiberationMono-Italic.ttf", MONO_ITALIC_BYTES),
        ("LiberationSerif-Regular.ttf", SERIF_REGULAR_BYTES),
        ("LiberationSerif-Bold.ttf", SERIF_BOLD_BYTES),
        ("LiberationSerif-Italic.ttf", SERIF_ITALIC_BYTES),
    ];
    for &(name, bytes) in files {
        fs::write(dir.join(name), bytes).expect("write pinned font bytes");
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Fast isolated child mode: `--render-backend <wgpu|skia> <scene_id> <out_png>`
    if args.first().map(String::as_str) == Some("--render-backend") {
        let backend = args.get(1).expect("--render-backend expects backend");
        let scene_id = args.get(2).expect("--render-backend expects scene_id");
        let out_png = PathBuf::from(args.get(3).expect("--render-backend expects out_png"));
        let scene = all_scenes()
            .into_iter()
            .find(|s| s.id == scene_id)
            .expect("matching scene_id");
        let img = match backend.as_str() {
            "wgpu" => {
                let elem = scene.root.to_iced_wgpu(scene.width as f32, scene.is_dark);
                render_iced_wgpu_element_sized(elem, scene.width, scene.height)
            }
            "skia" => {
                let elem = scene.root.to_iced_skia(scene.width as f32, scene.is_dark);
                render_iced_element_sized(elem, scene.width, scene.height)
            }
            other => {
                eprintln!("Unknown backend: {other}");
                return ExitCode::from(2);
            }
        };
        write_png_rgba(&out_png, &img);
        return ExitCode::SUCCESS;
    }

    let mut wave_filter: Option<u32> = None;
    let mut name_filters: Vec<String> = Vec::new();
    let mut diff_dir: Option<PathBuf> = None;
    let mut export_layers_dir: Option<PathBuf> = None;
    let mut wave_sheet: Option<PathBuf> = None;
    let mut json_out: Option<PathBuf> = None;
    let mut browser_arg: Option<String> = None;
    let mut allow_fail = false;
    let mut always_sheet = false;

    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "--wave" => {
                idx += 1;
                wave_filter = Some(
                    args.get(idx)
                        .expect("--wave expects an integer")
                        .parse()
                        .expect("--wave must be a u32"),
                );
            }
            "--filter" | "--scenes" => {
                idx += 1;
                let val = args.get(idx).expect("--filter/--scenes expects a value");
                for part in val.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    name_filters.push(part.to_owned());
                }
            }
            "--diff-dir" => {
                idx += 1;
                diff_dir = Some(PathBuf::from(
                    args.get(idx).expect("--diff-dir expects a path"),
                ));
            }
            "--export-layers" => {
                idx += 1;
                export_layers_dir = Some(PathBuf::from(
                    args.get(idx).expect("--export-layers expects a path"),
                ));
            }
            "--wave-sheet" => {
                idx += 1;
                wave_sheet = Some(PathBuf::from(
                    args.get(idx).expect("--wave-sheet expects a path"),
                ));
            }
            "--json-out" => {
                idx += 1;
                json_out = Some(PathBuf::from(
                    args.get(idx).expect("--json-out expects a path"),
                ));
            }
            "--browser" => {
                idx += 1;
                browser_arg = Some(args.get(idx).expect("--browser expects a path").clone());
            }
            "--allow-fail" => {
                allow_fail = true;
            }
            "--always-sheet" => {
                always_sheet = true;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                return ExitCode::from(2);
            }
        }
        idx += 1;
    }

    let scenes: Vec<FuzzScene> = all_scenes()
        .into_iter()
        .filter(|s| wave_filter.is_none_or(|w| s.wave == w))
        .filter(|s| {
            name_filters.is_empty()
                || name_filters.iter().any(|f| {
                    s.id.contains(f.as_str())
                        || s.mdn_property.contains(f.as_str())
                        || s.title.contains(f.as_str())
                })
        })
        .collect();

    if scenes.is_empty() {
        eprintln!("No MDN fuzzer scenes matched filters.");
        return ExitCode::from(2);
    }

    let root = workspace_root();
    let temp = TempDirGuard::new();
    let html_dir = temp.path().join("html");
    let raw_dir = temp.path().join("raw");
    let profile_dir = temp.path().join("chrome-profile");
    fs::create_dir_all(&html_dir).expect("create html dir");
    fs::create_dir_all(&raw_dir).expect("create raw dir");
    write_pinned_fonts(&html_dir);

    let out_diff_dir = diff_dir.unwrap_or_else(|| temp.path().join("diffs"));
    fs::create_dir_all(&out_diff_dir).expect("create diff out dir");
    if let Some(ref layers_dir) = export_layers_dir {
        fs::create_dir_all(layers_dir).expect("create export-layers dir");
    }

    // 1. Compile Tailwind CSS v4 HTML documents for all scenes upfront.
    let mut manifest_scenes = Vec::with_capacity(scenes.len());
    for scene in &scenes {
        let html_path = html_dir.join(format!("{}.html", scene.id));
        let html_png = raw_dir.join(format!("{}_html.png", scene.id));
        let doc = scene
            .root
            .to_parity_node()
            .to_html_document_sized(scene.width, scene.height, scene.is_dark);
        fs::write(&html_path, doc).expect("write scene HTML");
        manifest_scenes.push(format!(
            "{{\"id\":{},\"htmlPath\":{},\"outPngPath\":{},\"width\":{},\"height\":{}}}",
            json_escape(scene.id),
            json_escape(&html_path.to_string_lossy()),
            json_escape(&html_png.to_string_lossy()),
            scene.width,
            scene.height
        ));
    }

    let browser = resolve_browser(browser_arg.as_deref());
    let manifest_path = temp.path().join("batch_manifest.json");
    let manifest_json = format!(
        "{{\"browser\":{},\"profileDir\":{},\"scenes\":[{}]}}",
        json_escape(&browser),
        json_escape(&profile_dir.to_string_lossy()),
        manifest_scenes.join(",")
    );
    fs::write(&manifest_path, manifest_json).expect("write batch manifest");

    // 2. Capture ALL Chromium screenshots in ONE short headless browser run.
    let node_bin = std::env::var("ISS_NODE_BIN").unwrap_or_else(|_| String::from("node"));
    let batch_script = root.join("tools").join("mdn_batch_shot.mjs");
    let shot_status = Command::new(&node_bin)
        .arg(&batch_script)
        .arg(&manifest_path)
        .status()
        .expect("run mdn_batch_shot.mjs");
    assert!(
        shot_status.success(),
        "Chromium batch screenshotter failed with status {shot_status}"
    );

    // 3. Render native ISS (`wgpu` + `tiny-skia`), compute exact diff metrics, and collect report JSON.
    let mut result_entries = Vec::with_capacity(scenes.len());
    let mut failing_count = 0usize;

    println!();
    println!(
        "{:<38} | {:<16} | {:>10} | {:>8} | {:>10} | {:>8} | Status",
        "Scene", "MDN Property", "wgpu <=16", "wgpu MAE", "skia <=16", "skia MAE"
    );
    println!("{}", "-".repeat(118));

    for scene in &scenes {
        let mut parse_errors = Vec::new();
        scene.root.collect_parse_errors(&mut parse_errors);

        let html_png_path = raw_dir.join(format!("{}_html.png", scene.id));
        let wgpu_png_path = raw_dir.join(format!("{}_wgpu.png", scene.id));
        let skia_png_path = raw_dir.join(format!("{}_skia.png", scene.id));
        let diff_png_path = out_diff_dir.join(format!("{}.png", scene.id));

        let html_img = read_png_rgba(&html_png_path);
        // Run each backend render in its own serialized child process so a panic in one scene
        // never poisons global `WGPU_RENDERER` or thread-local compositor pools for later scenes.
        let (wgpu_img, wgpu_panic) = match render_backend_isolated("wgpu", scene, &wgpu_png_path) {
            Ok(img) => (img, None),
            Err(msg) => {
                let blank = blank_panic_image(scene.width, scene.height);
                write_png_rgba(&wgpu_png_path, &blank);
                (blank, Some(msg))
            }
        };
        let (skia_img, skia_panic) = match render_backend_isolated("skia", scene, &skia_png_path) {
            Ok(img) => (img, None),
            Err(msg) => {
                let blank = blank_panic_image(scene.width, scene.height);
                write_png_rgba(&skia_png_path, &blank);
                (blank, Some(msg))
            }
        };

        if let Some(ref layers_dir) = export_layers_dir {
            let scene_dir = layers_dir.join(scene.id);
            fs::create_dir_all(&scene_dir).expect("create scene export-layers dir");
            fs::copy(&html_png_path, scene_dir.join("chromium.png"))
                .expect("export chromium.png");
            fs::copy(&wgpu_png_path, scene_dir.join("iss_wgpu.png"))
                .expect("export iss_wgpu.png");
            fs::copy(&skia_png_path, scene_dir.join("iss_skia.png"))
                .expect("export iss_skia.png");
        }

        let zero_stats = DiffStats {
            tol16_pct: 0.0,
            tol8_pct: 0.0,
            exact_pct: 0.0,
            mae_rgb: 255.0,
            max_diff: 255,
        };
        let wgpu_stats = if wgpu_panic.is_some() {
            zero_stats
        } else {
            compute_diff_stats(&html_img, &wgpu_img)
        };
        let skia_stats = if skia_panic.is_some() {
            zero_stats
        } else {
            compute_diff_stats(&html_img, &skia_img)
        };

        let needs_diff_png = wgpu_panic.is_some()
            || skia_panic.is_some()
            || !parse_errors.is_empty()
            || wgpu_stats.tol16_pct < PASS_MIN_TOL16_PCT
            || wgpu_stats.mae_rgb > PASS_MAX_MAE
            || skia_stats.tol16_pct < PASS_MIN_TOL16_PCT
            || skia_stats.mae_rgb > PASS_MAX_MAE;

        if needs_diff_png {
            failing_count += 1;
        }

        let status = if wgpu_panic.is_some() && skia_panic.is_some() {
            String::from("PANIC (BOTH)")
        } else if wgpu_panic.is_some() {
            String::from("PANIC (wgpu)")
        } else if skia_panic.is_some() {
            String::from("PANIC (skia)")
        } else if !parse_errors.is_empty() {
            format!("PARSE FAIL ({})", parse_errors.len())
        } else if needs_diff_png {
            String::from("VISUAL FAIL")
        } else {
            String::from("PASS")
        };

        println!(
            "{:<38} | {:<16} | {:>9.2}% | {:>8.2} | {:>9.2}% | {:>8.2} | {}",
            scene.id,
            scene.mdn_property,
            wgpu_stats.tol16_pct,
            wgpu_stats.mae_rgb,
            skia_stats.tol16_pct,
            skia_stats.mae_rgb,
            status
        );
        if let Some(ref p) = wgpu_panic {
            println!("    wgpu panic: {p}");
        }
        if let Some(ref p) = skia_panic {
            println!("    skia panic: {p}");
        }
        if !parse_errors.is_empty() {
            for (tok, msg) in &parse_errors {
                println!("    rejected token: {tok} ({msg})");
            }
        }

        let errs_json: Vec<String> = parse_errors
            .iter()
            .map(|(tok, msg)| {
                format!(
                    "{{\"token\":{},\"error\":{}}}",
                    json_escape(tok),
                    json_escape(msg)
                )
            })
            .collect();
        let wgpu_panic_json = wgpu_panic
            .as_deref()
            .map_or_else(|| String::from("null"), json_escape);
        let skia_panic_json = skia_panic
            .as_deref()
            .map_or_else(|| String::from("null"), json_escape);

        result_entries.push(format!(
            concat!(
                "{{",
                "\"id\":{},\"wave\":{},\"mdn_property\":{},\"mdn_url\":{},\"title\":{},",
                "\"tested_classes\":{},\"width\":{},\"height\":{},",
                "\"html_png\":{},\"wgpu_png\":{},\"skia_png\":{},\"diff_png_path\":{},",
                "\"wgpu_tol16_pct\":{:.4},\"wgpu_tol8_pct\":{:.4},\"wgpu_exact_pct\":{:.4},\"wgpu_mae\":{:.4},\"wgpu_max_diff\":{},",
                "\"skia_tol16_pct\":{:.4},\"skia_tol8_pct\":{:.4},\"skia_exact_pct\":{:.4},\"skia_mae\":{:.4},\"skia_max_diff\":{},",
                "\"wgpu_panic\":{},\"skia_panic\":{},\"parse_errors\":[{}],\"needs_diff_png\":{}",
                "}}"
            ),
            json_escape(scene.id),
            scene.wave,
            json_escape(scene.mdn_property),
            json_escape(scene.mdn_url),
            json_escape(scene.title),
            json_escape(scene.tested_classes),
            scene.width,
            scene.height,
            json_escape(&html_png_path.to_string_lossy()),
            json_escape(&wgpu_png_path.to_string_lossy()),
            json_escape(&skia_png_path.to_string_lossy()),
            json_escape(&diff_png_path.to_string_lossy()),
            wgpu_stats.tol16_pct,
            wgpu_stats.tol8_pct,
            wgpu_stats.exact_pct,
            wgpu_stats.mae_rgb,
            wgpu_stats.max_diff,
            skia_stats.tol16_pct,
            skia_stats.tol8_pct,
            skia_stats.exact_pct,
            skia_stats.mae_rgb,
            skia_stats.max_diff,
            wgpu_panic_json,
            skia_panic_json,
            errs_json.join(","),
            if needs_diff_png { "true" } else { "false" }
        ));
    }

    let wave_sheet_json = match &wave_sheet {
        Some(p) => json_escape(&p.to_string_lossy()),
        None => String::from("null"),
    };
    let export_layers_json = match &export_layers_dir {
        Some(p) => json_escape(&p.to_string_lossy()),
        None => String::from("null"),
    };

    let report_json = format!(
        "{{\"repo_root\":{},\"diff_out_dir\":{},\"export_layers_dir\":{},\"wave_sheet_path\":{},\"always_sheet\":{},\"results\":[{}]}}",
        json_escape(&root.to_string_lossy()),
        json_escape(&out_diff_dir.to_string_lossy()),
        export_layers_json,
        wave_sheet_json,
        if always_sheet { "true" } else { "false" },
        result_entries.join(",")
    );

    let report_path = temp.path().join("report.json");
    fs::write(&report_path, &report_json).expect("write report.json");
    if let Some(ref dst) = json_out {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).expect("create json-out parent dir");
        }
        fs::write(dst, &report_json).expect("write --json-out");
    }

    // 4. Compose crisp labeled 3-panel diff PNGs + CRT layer exports + optional wave sheet.
    if failing_count > 0 || export_layers_dir.is_some() || (always_sheet && wave_sheet.is_some()) {
        let compose_script = root.join("tools").join("mdn_compose_diff.py");
        let comp_status = Command::new("python3")
            .arg(&compose_script)
            .arg(&report_path)
            .status()
            .expect("run mdn_compose_diff.py");
        assert!(
            comp_status.success(),
            "mdn_compose_diff.py failed with status {comp_status}"
        );
    }

    println!();
    println!(
        "Completed {} scene(s): {} failing (<{:.1}% or MAE>{:.1} or parse error or panic), diffs saved in {}",
        scenes.len(),
        failing_count,
        PASS_MIN_TOL16_PCT,
        PASS_MAX_MAE,
        out_diff_dir.display()
    );
    if failing_count > 0 && !allow_fail {
        eprintln!(
            "FAIL CLOSED: {failing_count} scene(s) failed visual parity, parsing, or backend execution (pass --allow-fail for exploratory discovery waves)."
        );
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
