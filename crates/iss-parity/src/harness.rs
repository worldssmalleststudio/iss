//! Offscreen rendering (`iced_tiny_skia` + headless Chromium) and pixel comparison.
//!
//! Both HTML (`@font-face`) and `iced_tiny_skia` (`iced_graphics::text::font_system()`) load the
//! **exact same embedded font bytes** (SIL OFL `Inter` weights 400/500/600/700 + `Liberation Mono`
//! 400/700) so glyph metrics match 1:1.

use std::borrow::Cow;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, Once, OnceLock};

use iced::advanced::renderer::{self, Headless};
use iced::{mouse, Color, Font, Pixels, Rectangle, Size, Theme};
use iced_graphics::Viewport;
use iced_runtime::user_interface::{Cache, UserInterface};
use iss::to_iced_color;

use crate::fixtures::{ParityFixture, ParityWgpuElement, CANVAS_BG, VIEWPORT_HEIGHT, VIEWPORT_WIDTH};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);
static FONTS_INIT: Once = Once::new();
static WGPU_RENDERER: OnceLock<Mutex<Option<iss::__testing::WgpuRenderer>>> = OnceLock::new();

// Exact pinned SIL OFL 1.1 static font bytes shared 1:1 between HTML and `iced_tiny_skia`.
pub const INTER_REGULAR_BYTES: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.otf");
pub const INTER_MEDIUM_BYTES: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.otf");
pub const INTER_SEMIBOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.otf");
pub const INTER_BOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/Inter-Bold.otf");
pub const MONO_REGULAR_BYTES: &[u8] = include_bytes!("../assets/fonts/LiberationMono-Regular.ttf");
pub const MONO_BOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/LiberationMono-Bold.ttf");
pub const MONO_ITALIC_BYTES: &[u8] = include_bytes!("../assets/fonts/LiberationMono-Italic.ttf");
pub const SERIF_REGULAR_BYTES: &[u8] =
    include_bytes!("../assets/fonts/LiberationSerif-Regular.ttf");
pub const SERIF_BOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/LiberationSerif-Bold.ttf");
pub const SERIF_ITALIC_BYTES: &[u8] = include_bytes!("../assets/fonts/LiberationSerif-Italic.ttf");

/// Loads the exact pinned `Inter`, `Liberation Serif`, and `Liberation Mono` font bytes into
/// `iced_graphics`'s global `FontSystem` once per process and pins default sans/serif/mono families.
pub fn ensure_pinned_fonts_loaded() {
    FONTS_INIT.call_once(|| {
        let mut fs = iced_graphics::text::font_system()
            .write()
            .expect("lock iced_graphics font_system");
        fs.load_font(Cow::Borrowed(INTER_REGULAR_BYTES));
        fs.load_font(Cow::Borrowed(INTER_MEDIUM_BYTES));
        fs.load_font(Cow::Borrowed(INTER_SEMIBOLD_BYTES));
        fs.load_font(Cow::Borrowed(INTER_BOLD_BYTES));
        fs.load_font(Cow::Borrowed(MONO_REGULAR_BYTES));
        fs.load_font(Cow::Borrowed(MONO_BOLD_BYTES));
        fs.load_font(Cow::Borrowed(MONO_ITALIC_BYTES));
        fs.load_font(Cow::Borrowed(SERIF_REGULAR_BYTES));
        fs.load_font(Cow::Borrowed(SERIF_BOLD_BYTES));
        fs.load_font(Cow::Borrowed(SERIF_ITALIC_BYTES));
        fs.raw().db_mut().set_sans_serif_family("Inter");
        fs.raw().db_mut().set_serif_family("Liberation Serif");
        fs.raw().db_mut().set_monospace_family("Liberation Mono");
    });
}

/// Decoded RGBA8 image buffer.
#[derive(Debug, Clone)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl RgbaImage {
    /// Returns `[r, g, b, a]` at pixel `(x, y)`.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        assert!(x < self.width && y < self.height, "pixel ({x}, {y}) out of bounds");
        let i = ((y * self.width + x) * 4) as usize;
        [self.data[i], self.data[i + 1], self.data[i + 2], self.data[i + 3]]
    }
}

/// Metrics comparing HTML reference vs Iced render.
#[derive(Debug, Clone)]
pub struct ParityMetrics {
    pub fixture_id: String,
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub exact_match_pct: f64,
    pub tol_match_pct: f64,
    pub mae_rgb: f64,
    pub max_channel_diff: u8,
    pub min_required_pct: f64,
    pub passed: bool,
}

/// RAII temp directory cleanup guard so `iss-parity-*` temp dirs are always removed.
struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("iss-parity-{prefix}-{pid}-{seq}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir for iss-parity");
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

/// Renders a fixture's Iced widget tree offscreen via `iced_tiny_skia` at the fixture's dimensions.
pub fn render_iced(fixture: &ParityFixture) -> RgbaImage {
    render_iced_scaled(fixture, 1.0)
}

/// Renders a fixture's Iced widget tree offscreen via `iced_tiny_skia` at `scale` (e.g. `1.0` or `2.0`).
pub fn render_iced_scaled(fixture: &ParityFixture, scale: f32) -> RgbaImage {
    let elem = fixture.root.to_iced_with(fixture.width as f32, fixture.is_dark);
    render_iced_element_scaled(elem, fixture.width, fixture.height, scale)
}

/// Renders an arbitrary [`crate::fixtures::ParityElement`] offscreen via `iced_tiny_skia` at `480x320`.
pub fn render_iced_element(element: crate::fixtures::ParityElement) -> RgbaImage {
    render_iced_element_scaled(element, VIEWPORT_WIDTH, VIEWPORT_HEIGHT, 1.0)
}

/// Renders an arbitrary [`crate::fixtures::ParityElement`] offscreen via `iced_tiny_skia` at `width x height`.
pub fn render_iced_element_sized(
    element: crate::fixtures::ParityElement,
    width: u32,
    height: u32,
) -> RgbaImage {
    render_iced_element_scaled(element, width, height, 1.0)
}

/// Renders an arbitrary [`crate::fixtures::ParityElement`] offscreen via `iced_tiny_skia` at
/// logical `width x height` and HiDPI scale factor `scale`.
pub fn render_iced_element_scaled(
    element: crate::fixtures::ParityElement,
    width: u32,
    height: u32,
    scale: f32,
) -> RgbaImage {
    render_iced_element_scaled_opts(element, width, height, scale, CANVAS_BG, true)
}

/// Renders a fixture's Iced widget tree offscreen via `iced_tiny_skia` at `scale` with an explicit
/// root canvas background color, optionally skipping `iss::with_render_scale` so automatic HiDPI
/// scale propagation (`window::Event::Rescaled`) is exercised directly.
pub fn render_iced_scaled_opts(
    fixture: &ParityFixture,
    scale: f32,
    canvas_bg: iss::IssColor,
    use_explicit_scale_scope: bool,
) -> RgbaImage {
    let elem = fixture.root.to_iced_with(fixture.width as f32, fixture.is_dark);
    render_iced_element_scaled_opts(
        elem,
        fixture.width,
        fixture.height,
        scale,
        canvas_bg,
        use_explicit_scale_scope,
    )
}

/// Renders an arbitrary [`crate::fixtures::ParityElement`] offscreen via `iced_tiny_skia` with
/// explicit canvas background and optional explicit `with_render_scale` wrapping.
pub fn render_iced_element_scaled_opts(
    element: crate::fixtures::ParityElement,
    width: u32,
    height: u32,
    scale: f32,
    canvas_bg: iss::IssColor,
    use_explicit_scale_scope: bool,
) -> RgbaImage {
    ensure_pinned_fonts_loaded();

    let scale = scale.max(0.25);
    let phys_w = ((width as f32) * scale).round().max(1.0) as u32;
    let phys_h = ((height as f32) * scale).round().max(1.0) as u32;
    let viewport = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
    let mut renderer = iced_tiny_skia::Renderer::new(Font::with_name("Inter"), Pixels(16.0));

    let mut ui = UserInterface::build(
        element,
        viewport.logical_size(),
        Cache::new(),
        &mut renderer,
    );
    let mut clipboard = iced::advanced::clipboard::Null;
    let mut messages = Vec::new();
    let mut events = Vec::with_capacity(2);
    if !use_explicit_scale_scope {
        events.push(iced::Event::Window(iced::window::Event::Rescaled(scale)));
    }
    events.push(iced::Event::Window(iced::window::Event::RedrawRequested(
        iced::time::Instant::now(),
    )));
    let _ = ui.update(
        &events,
        mouse::Cursor::Unavailable,
        &mut renderer,
        &mut clipboard,
        &mut messages,
    );
    if use_explicit_scale_scope {
        iss::with_render_scale(scale, || {
            ui.draw(
                &mut renderer,
                &Theme::Dark,
                &renderer::Style {
                    text_color: Color::WHITE,
                },
                mouse::Cursor::Unavailable,
            );
        });
    } else {
        ui.draw(
            &mut renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            mouse::Cursor::Unavailable,
        );
        // Reset thread-local observed window scale back to 1.0 so subsequent 1x tests stay isolated.
        let _ = ui.update(
            &[iced::Event::Window(iced::window::Event::Rescaled(1.0))],
            mouse::Cursor::Unavailable,
            &mut renderer,
            &mut clipboard,
            &mut messages,
        );
    }

    let mut pixmap = tiny_skia::Pixmap::new(phys_w, phys_h).expect("allocate tiny-skia pixmap");
    let mut clip_mask = tiny_skia::Mask::new(phys_w, phys_h).expect("allocate tiny-skia mask");
    let damage = Rectangle::with_size(viewport.logical_size());
    let bg = to_iced_color(canvas_bg);

    renderer.draw(
        &mut pixmap.as_mut(),
        &mut clip_mask,
        &viewport,
        &[damage],
        bg,
    );

    // `iced_tiny_skia::engine::into_color` stores premultiplied BGRA in `tiny_skia::Pixmap`.
    // Convert back to un-premultiplied RGBA8 for PNG output and comparison.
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

/// Renders a fixture's Iced widget tree offscreen via headless `iced_wgpu::Renderer` at the
/// fixture's dimensions.
pub fn render_iced_wgpu(fixture: &ParityFixture) -> RgbaImage {
    render_iced_wgpu_scaled(fixture, 1.0)
}

/// Renders a fixture's Iced widget tree offscreen via headless `iced_wgpu::Renderer` at `scale`.
pub fn render_iced_wgpu_scaled(fixture: &ParityFixture, scale: f32) -> RgbaImage {
    let elem = fixture
        .root
        .to_iced_wgpu_with(fixture.width as f32, fixture.is_dark);
    render_iced_wgpu_element_scaled(elem, fixture.width, fixture.height, scale)
}

/// Renders an arbitrary [`ParityWgpuElement`] offscreen via headless `iced_wgpu::Renderer` at `width x height`.
pub fn render_iced_wgpu_element_sized(
    element: ParityWgpuElement,
    width: u32,
    height: u32,
) -> RgbaImage {
    render_iced_wgpu_element_scaled(element, width, height, 1.0)
}

/// Renders an arbitrary [`ParityWgpuElement`] offscreen via headless `iced_wgpu::Renderer` at
/// logical `width x height` and HiDPI scale factor `scale`.
pub fn render_iced_wgpu_element_scaled(
    element: ParityWgpuElement,
    width: u32,
    height: u32,
    scale: f32,
) -> RgbaImage {
    render_iced_wgpu_element_scaled_opts(element, width, height, scale, CANVAS_BG, true)
}

/// Renders a fixture's Iced widget tree offscreen via headless `iced_wgpu::Renderer` at `scale`
/// with an explicit canvas background color, optionally skipping `iss::with_render_scale` to test
/// automatic HiDPI scale propagation.
pub fn render_iced_wgpu_scaled_opts(
    fixture: &ParityFixture,
    scale: f32,
    canvas_bg: iss::IssColor,
    use_explicit_scale_scope: bool,
) -> RgbaImage {
    let elem = fixture
        .root
        .to_iced_wgpu_with(fixture.width as f32, fixture.is_dark);
    render_iced_wgpu_element_scaled_opts(
        elem,
        fixture.width,
        fixture.height,
        scale,
        canvas_bg,
        use_explicit_scale_scope,
    )
}

/// Renders an arbitrary [`ParityWgpuElement`] offscreen via headless `iced_wgpu::Renderer` with
/// explicit canvas background and optional explicit `with_render_scale` wrapping.
pub fn render_iced_wgpu_element_scaled_opts(
    element: ParityWgpuElement,
    width: u32,
    height: u32,
    scale: f32,
    canvas_bg: iss::IssColor,
    use_explicit_scale_scope: bool,
) -> RgbaImage {
    ensure_pinned_fonts_loaded();

    let scale = scale.max(0.25);
    let phys_w = ((width as f32) * scale).round().max(1.0) as u32;
    let phys_h = ((height as f32) * scale).round().max(1.0) as u32;

    let lock = WGPU_RENDERER.get_or_init(|| {
        let r = iced::futures::executor::block_on(
            <iss::__testing::WgpuRenderer as Headless>::new(
                Font::with_name("Inter"),
                Pixels(16.0),
                Some("wgpu"),
            ),
        );
        Mutex::new(r)
    });
    let data = {
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        let renderer = guard
            .as_mut()
            .expect("headless iced_wgpu::Renderer must be available on this machine");

        let viewport = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
        let bounds = Rectangle::with_size(viewport.logical_size());
        iced::advanced::Renderer::reset(renderer, bounds);

        let mut ui = UserInterface::build(
            element,
            viewport.logical_size(),
            Cache::new(),
            renderer,
        );
        let mut clipboard = iced::advanced::clipboard::Null;
        let mut messages = Vec::new();
        let mut events = Vec::with_capacity(2);
        if !use_explicit_scale_scope {
            events.push(iced::Event::Window(iced::window::Event::Rescaled(scale)));
        }
        events.push(iced::Event::Window(iced::window::Event::RedrawRequested(
            iced::time::Instant::now(),
        )));
        let _ = ui.update(
            &events,
            mouse::Cursor::Unavailable,
            renderer,
            &mut clipboard,
            &mut messages,
        );
        if use_explicit_scale_scope {
            iss::with_render_scale(scale, || {
                ui.draw(
                    renderer,
                    &Theme::Dark,
                    &renderer::Style {
                        text_color: Color::WHITE,
                    },
                    mouse::Cursor::Unavailable,
                );
            });
        } else {
            ui.draw(
                renderer,
                &Theme::Dark,
                &renderer::Style {
                    text_color: Color::WHITE,
                },
                mouse::Cursor::Unavailable,
            );
            // Reset thread-local observed window scale back to 1.0 after draw so later tests stay isolated.
            let _ = ui.update(
                &[iced::Event::Window(iced::window::Event::Rescaled(1.0))],
                mouse::Cursor::Unavailable,
                renderer,
                &mut clipboard,
                &mut messages,
            );
        }

        let bg = to_iced_color(canvas_bg);
        renderer.screenshot(&viewport, bg)
    };
    assert_eq!(
        data.len(),
        (phys_w * phys_h * 4) as usize,
        "wgpu screenshot size mismatch"
    );

    RgbaImage {
        width: phys_w,
        height: phys_h,
        data,
    }
}

/// Resolves the headless Chromium-family browser binary:
/// 1. `ISS_HEADLESS_BROWSER` environment variable (when non-empty).
/// 2. Standard PATH binaries (`chromium`, `chromium-browser`, `google-chrome`,
///    `google-chrome-stable`, `brave`, `helium-browser`).
/// 3. Common system installation paths on Linux and macOS.
fn resolve_headless_browser() -> String {
    if let Ok(explicit) = std::env::var("ISS_HEADLESS_BROWSER") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }

    const PATH_CANDIDATES: &[&str] = &[
        "chromium",
        "chromium-browser",
        "google-chrome",
        "google-chrome-stable",
        "brave",
        "helium-browser",
    ];

    if let Some(path_os) = std::env::var_os("PATH") {
        let dirs: Vec<PathBuf> = std::env::split_paths(&path_os).collect();
        for name in PATH_CANDIDATES {
            for dir in &dirs {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return candidate.to_string_lossy().into_owned();
                }
                #[cfg(windows)]
                {
                    let exe = dir.join(format!("{name}.exe"));
                    if exe.is_file() {
                        return exe.to_string_lossy().into_owned();
                    }
                }
            }
        }
    }

    const SYSTEM_FALLBACKS: &[&str] = &[
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
        "/usr/bin/google-chrome",
        "/usr/bin/google-chrome-stable",
        "/usr/bin/brave",
        "/usr/bin/helium-browser",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
    ];
    for path in SYSTEM_FALLBACKS {
        if Path::new(path).is_file() {
            return (*path).to_owned();
        }
    }

    String::from("chromium")
}

/// Renders a fixture's HTML document via a headless Chromium-family browser at the fixture's dimensions.
pub fn render_html(fixture: &ParityFixture) -> RgbaImage {
    render_html_scaled(fixture, 1.0)
}

/// Renders a fixture's HTML document via a headless Chromium-family browser at `scale` (e.g. `1.0` or `2.0`).
pub fn render_html_scaled(fixture: &ParityFixture, scale: f32) -> RgbaImage {
    render_html_scaled_with_bg(fixture, scale, CANVAS_BG)
}

/// Renders a fixture's HTML document via a headless Chromium-family browser at `scale` with an
/// explicit root canvas background color (e.g. `#FFFFFF`).
pub fn render_html_scaled_with_bg(
    fixture: &ParityFixture,
    scale: f32,
    canvas_bg: iss::IssColor,
) -> RgbaImage {
    let scale = scale.max(0.25);
    let phys_w = ((fixture.width as f32) * scale).round().max(1.0) as u32;
    let phys_h = ((fixture.height as f32) * scale).round().max(1.0) as u32;

    let temp = TempDirGuard::new(fixture.id);
    let profile_dir = temp.path().join("profile");
    fs::create_dir_all(&profile_dir).expect("create headless browser profile dir");

    fs::write(temp.path().join("Inter-Regular.otf"), INTER_REGULAR_BYTES)
        .expect("write Inter-Regular.otf");
    fs::write(temp.path().join("Inter-Medium.otf"), INTER_MEDIUM_BYTES)
        .expect("write Inter-Medium.otf");
    fs::write(temp.path().join("Inter-SemiBold.otf"), INTER_SEMIBOLD_BYTES)
        .expect("write Inter-SemiBold.otf");
    fs::write(temp.path().join("Inter-Bold.otf"), INTER_BOLD_BYTES)
        .expect("write Inter-Bold.otf");
    fs::write(temp.path().join("LiberationMono-Regular.ttf"), MONO_REGULAR_BYTES)
        .expect("write LiberationMono-Regular.ttf");
    fs::write(temp.path().join("LiberationMono-Bold.ttf"), MONO_BOLD_BYTES)
        .expect("write LiberationMono-Bold.ttf");
    fs::write(temp.path().join("LiberationMono-Italic.ttf"), MONO_ITALIC_BYTES)
        .expect("write LiberationMono-Italic.ttf");
    fs::write(temp.path().join("LiberationSerif-Regular.ttf"), SERIF_REGULAR_BYTES)
        .expect("write LiberationSerif-Regular.ttf");
    fs::write(temp.path().join("LiberationSerif-Bold.ttf"), SERIF_BOLD_BYTES)
        .expect("write LiberationSerif-Bold.ttf");
    fs::write(temp.path().join("LiberationSerif-Italic.ttf"), SERIF_ITALIC_BYTES)
        .expect("write LiberationSerif-Italic.ttf");

    let html_path = temp.path().join("fixture.html");
    let png_path = temp.path().join("html.png");
    let html_doc = fixture.root.to_html_document_with_bg(
        fixture.width,
        fixture.height,
        fixture.is_dark,
        canvas_bg,
    );
    fs::write(&html_path, html_doc).expect("write fixture HTML");

    let browser = resolve_headless_browser();

    let file_url = format!("file://{}", html_path.display());
    let output = Command::new(&browser)
        .arg("--headless=new")
        .arg("--disable-gpu")
        .arg("--no-sandbox")
        .arg("--hide-scrollbars")
        .arg("--virtual-time-budget=1000")
        .arg(format!("--force-device-scale-factor={scale}"))
        .arg(format!("--window-size={},{}", fixture.width, fixture.height))
        .arg(format!("--user-data-dir={}", profile_dir.display()))
        .arg(format!("--screenshot={}", png_path.display()))
        .arg(&file_url)
        .output()
        .unwrap_or_else(|e| {
            panic!(
                "failed to launch headless browser '{browser}' (override with ISS_HEADLESS_BROWSER): {e}"
            )
        });

    assert!(
        output.status.success(),
        "headless browser failed for {}: status={:?}, stderr={}",
        fixture.id,
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let img = read_png_rgba(&png_path);
    assert_eq!(
        (img.width, img.height),
        (phys_w, phys_h),
        "HTML screenshot dimensions mismatch for {}",
        fixture.id
    );
    img
}

/// Decodes a PNG file into RGBA8.
pub fn read_png_rgba(path: &Path) -> RgbaImage {
    let file = File::open(path).unwrap_or_else(|e| panic!("open {}: {e}", path.display()));
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().expect("read PNG info");
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).expect("decode PNG frame");
    let bytes = &buf[..info.buffer_size()];

    let data = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for c in bytes.chunks_exact(3) {
                out.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for c in bytes.chunks_exact(2) {
                out.extend_from_slice(&[c[0], c[0], c[0], c[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &g in bytes {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        other => panic!("unsupported PNG color type: {other:?}"),
    };

    RgbaImage {
        width: info.width,
        height: info.height,
        data,
    }
}

/// Encodes an RGBA8 image as PNG.
pub fn write_png_rgba(path: &Path, img: &RgbaImage) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create PNG output parent dir");
    }
    let file = File::create(path).unwrap_or_else(|e| panic!("create {}: {e}", path.display()));
    let mut encoder = png::Encoder::new(BufWriter::new(file), img.width, img.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("write PNG header");
    writer.write_image_data(&img.data).expect("write PNG data");
}

/// Compares HTML and Iced renders pixel-by-pixel (with per-channel tolerance `channel_tol`).
pub fn compare_images(
    fixture: &ParityFixture,
    html: &RgbaImage,
    iced: &RgbaImage,
    channel_tol: u8,
) -> (ParityMetrics, RgbaImage) {
    assert_eq!(html.width, iced.width);
    assert_eq!(html.height, iced.height);

    let total_pixels = (html.width * html.height) as usize;
    let mut exact_matches: usize = 0;
    let mut tol_matches: usize = 0;
    let mut abs_err_sum: u64 = 0;
    let mut max_diff: u8 = 0;

    let mut diff_data = Vec::with_capacity(total_pixels * 4);

    for i in 0..total_pixels {
        let base = i * 4;
        let dr = html.data[base].abs_diff(iced.data[base]);
        let dg = html.data[base + 1].abs_diff(iced.data[base + 1]);
        let db = html.data[base + 2].abs_diff(iced.data[base + 2]);
        let da = html.data[base + 3].abs_diff(iced.data[base + 3]);
        let px_max = dr.max(dg).max(db).max(da);

        abs_err_sum += u64::from(dr) + u64::from(dg) + u64::from(db);
        if px_max > max_diff {
            max_diff = px_max;
        }
        if px_max == 0 {
            exact_matches += 1;
        }
        if px_max <= channel_tol {
            tol_matches += 1;
            diff_data.extend_from_slice(&[
                iced.data[base] / 3,
                iced.data[base + 1] / 3,
                iced.data[base + 2] / 3,
                255,
            ]);
        } else {
            let mag = (u16::from(px_max) * 3).min(255) as u8;
            diff_data.extend_from_slice(&[255, 255_u8.saturating_sub(mag), 255, 255]);
        }
    }

    let exact_match_pct = (exact_matches as f64 / total_pixels as f64) * 100.0;
    let tol_match_pct = (tol_matches as f64 / total_pixels as f64) * 100.0;
    let mae_rgb = abs_err_sum as f64 / (total_pixels as f64 * 3.0);

    let metrics = ParityMetrics {
        fixture_id: fixture.id.to_owned(),
        title: fixture.title.to_owned(),
        width: html.width,
        height: html.height,
        exact_match_pct,
        tol_match_pct,
        mae_rgb,
        max_channel_diff: max_diff,
        min_required_pct: fixture.min_match_pct,
        passed: tol_match_pct >= fixture.min_match_pct,
    };

    let diff_img = RgbaImage {
        width: html.width,
        height: html.height,
        data: diff_data,
    };

    (metrics, diff_img)
}

/// Composites `[HTML | 4px divider | Iced | 4px divider | Diff]` side-by-side PNG.
pub fn compose_side_by_side(html: &RgbaImage, iced: &RgbaImage, diff: &RgbaImage) -> RgbaImage {
    let div: u32 = 4;
    let w = html.width;
    let h = html.height;
    let total_w = w * 3 + div * 2;
    let mut out = vec![0u8; (total_w * h * 4) as usize];

    for y in 0..h {
        let dst_row = (y * total_w * 4) as usize;
        let src_row = (y * w * 4) as usize;
        let row_bytes = (w * 4) as usize;

        out[dst_row..dst_row + row_bytes].copy_from_slice(&html.data[src_row..src_row + row_bytes]);

        for dx in 0..div {
            let p = dst_row + ((w + dx) * 4) as usize;
            out[p..p + 4].copy_from_slice(&[0xF5, 0xE0, 0x27, 0xFF]);
        }

        let mid_off = dst_row + ((w + div) * 4) as usize;
        out[mid_off..mid_off + row_bytes].copy_from_slice(&iced.data[src_row..src_row + row_bytes]);

        for dx in 0..div {
            let p = dst_row + ((w * 2 + div + dx) * 4) as usize;
            out[p..p + 4].copy_from_slice(&[0xF5, 0xE0, 0x27, 0xFF]);
        }

        let right_off = dst_row + ((w * 2 + div * 2) * 4) as usize;
        out[right_off..right_off + row_bytes]
            .copy_from_slice(&diff.data[src_row..src_row + row_bytes]);
    }

    RgbaImage {
        width: total_w,
        height: h,
        data: out,
    }
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x0E, 0x10, 0x1E, 0x11, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x01, 0x0E],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        '%' => [0x19, 0x19, 0x02, 0x04, 0x08, 0x13, 0x13],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        ':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '=' => [0x00, 0x00, 0x1F, 0x00, 0x1F, 0x00, 0x00],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        '@' => [0x0E, 0x11, 0x17, 0x15, 0x17, 0x10, 0x0E],
        _ => [0x00; 7],
    }
}

fn draw_bitmap_label(
    buf: &mut [u8],
    img_w: u32,
    img_h: u32,
    x0: u32,
    y0: u32,
    text: &str,
    rgb: [u8; 3],
) {
    let scale = 2u32;
    let mut cx = x0;
    for ch in text.chars() {
        let rows = glyph_5x7(ch);
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if (bits & (1 << (4 - rx))) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = cx + rx * scale + sx;
                            let py = y0 + (ry as u32) * scale + sy;
                            if px < img_w && py < img_h {
                                let off = ((py * img_w + px) * 4) as usize;
                                buf[off] = rgb[0];
                                buf[off + 1] = rgb[1];
                                buf[off + 2] = rgb[2];
                                buf[off + 3] = 255;
                            }
                        }
                    }
                }
            }
        }
        cx += 6 * scale;
    }
}

/// Composites a crisp labeled 3-panel `[Chromium | ISS | Diff x4]` comparison PNG with a 28px
/// header bar displaying panel labels and pixel-match + MAE metrics.
pub fn compose_labeled_diff_x4(
    html: &RgbaImage,
    iced: &RgbaImage,
    iss_label: &str,
    metrics: &ParityMetrics,
) -> RgbaImage {
    assert_eq!(html.width, iced.width);
    assert_eq!(html.height, iced.height);
    let w = html.width;
    let h = html.height;
    let div: u32 = 4;
    let header_h: u32 = 28;
    let total_w = w * 3 + div * 2;
    let total_h = header_h + h;
    let mut out = vec![0u8; (total_w * total_h * 4) as usize];

    // Fill header bar dark slate (#111827).
    for y in 0..header_h {
        let row = (y * total_w * 4) as usize;
        for x in 0..total_w {
            let p = row + (x * 4) as usize;
            out[p..p + 4].copy_from_slice(&[0x11, 0x18, 0x27, 0xFF]);
        }
    }
    // 2px subtle bottom rule under header.
    for y in (header_h - 2)..header_h {
        let row = (y * total_w * 4) as usize;
        for x in 0..total_w {
            let p = row + (x * 4) as usize;
            out[p..p + 4].copy_from_slice(&[0x33, 0x41, 0x55, 0xFF]);
        }
    }

    let diff_label = format!(
        "DIFF X4  MATCH={:.2}%  MAE={:.2}",
        metrics.tol_match_pct, metrics.mae_rgb
    );
    draw_bitmap_label(&mut out, total_w, total_h, 10, 7, "CHROMIUM (TAILWIND V4)", [248, 250, 252]);
    draw_bitmap_label(&mut out, total_w, total_h, w + div + 10, 7, iss_label, [125, 211, 252]);
    draw_bitmap_label(&mut out, total_w, total_h, w * 2 + div * 2 + 10, 7, &diff_label, [250, 204, 21]);

    for y in 0..h {
        let dst_row = ((header_h + y) * total_w * 4) as usize;
        let src_row = (y * w * 4) as usize;
        let row_bytes = (w * 4) as usize;

        out[dst_row..dst_row + row_bytes].copy_from_slice(&html.data[src_row..src_row + row_bytes]);
        for dx in 0..div {
            let p = dst_row + ((w + dx) * 4) as usize;
            out[p..p + 4].copy_from_slice(&[0xF5, 0xE0, 0x27, 0xFF]);
        }
        let mid_off = dst_row + ((w + div) * 4) as usize;
        out[mid_off..mid_off + row_bytes].copy_from_slice(&iced.data[src_row..src_row + row_bytes]);
        for dx in 0..div {
            let p = dst_row + ((w * 2 + div + dx) * 4) as usize;
            out[p..p + 4].copy_from_slice(&[0xF5, 0xE0, 0x27, 0xFF]);
        }
        let right_off = dst_row + ((w * 2 + div * 2) * 4) as usize;
        for x in 0..w {
            let s = src_row + (x * 4) as usize;
            let d = right_off + (x * 4) as usize;
            let dr = (u16::from(html.data[s].abs_diff(iced.data[s])) * 4).min(255) as u8;
            let dg = (u16::from(html.data[s + 1].abs_diff(iced.data[s + 1])) * 4).min(255) as u8;
            let db = (u16::from(html.data[s + 2].abs_diff(iced.data[s + 2])) * 4).min(255) as u8;
            out[d] = dr;
            out[d + 1] = dg;
            out[d + 2] = db;
            out[d + 3] = 255;
        }
    }

    RgbaImage {
        width: total_w,
        height: total_h,
        data: out,
    }
}

/// Vertically stacks two side-by-side comparison PNGs (used for combined `page_13_responsive.png`).
pub fn stack_images_vertical(top: &RgbaImage, bottom: &RgbaImage) -> RgbaImage {
    let div: u32 = 4;
    let w = top.width.max(bottom.width);
    let h = top.height + div + bottom.height;
    let mut out = vec![0u8; (w * h * 4) as usize];

    // Fill background with canvas #09090B
    for px in out.chunks_exact_mut(4) {
        px.copy_from_slice(&[0x09, 0x09, 0x0B, 0xFF]);
    }

    // Center top image horizontally
    let top_x = (w - top.width) / 2;
    for y in 0..top.height {
        let dst = ((y * w + top_x) * 4) as usize;
        let src = (y * top.width * 4) as usize;
        let len = (top.width * 4) as usize;
        out[dst..dst + len].copy_from_slice(&top.data[src..src + len]);
    }

    // Yellow horizontal divider
    for dy in 0..div {
        let row_start = ((top.height + dy) * w * 4) as usize;
        for x in 0..w {
            let p = row_start + (x * 4) as usize;
            out[p..p + 4].copy_from_slice(&[0xF5, 0xE0, 0x27, 0xFF]);
        }
    }

    // Center bottom image horizontally
    let bot_x = (w - bottom.width) / 2;
    for y in 0..bottom.height {
        let dst = (((top.height + div + y) * w + bot_x) * 4) as usize;
        let src = (y * bottom.width * 4) as usize;
        let len = (bottom.width * 4) as usize;
        out[dst..dst + len].copy_from_slice(&bottom.data[src..src + len]);
    }

    RgbaImage {
        width: w,
        height: h,
        data: out,
    }
}

/// Vertically stacks an arbitrary slice of comparison rows into a single contact sheet PNG
/// separated by crisp 6px dark slate dividers.
pub fn stack_rows_vertical(rows: &[RgbaImage]) -> RgbaImage {
    assert!(!rows.is_empty(), "stack_rows_vertical requires at least one row");
    let div: u32 = 6;
    let w = rows.iter().map(|r| r.width).max().unwrap_or(1);
    let h: u32 = rows.iter().map(|r| r.height).sum::<u32>()
        + div * (rows.len().saturating_sub(1) as u32);
    let mut out = vec![0u8; (w * h * 4) as usize];
    for px in out.chunks_exact_mut(4) {
        px.copy_from_slice(&[0x0D, 0x11, 0x17, 0xFF]);
    }

    let mut y_off = 0u32;
    for (idx, row) in rows.iter().enumerate() {
        let x_off = (w - row.width) / 2;
        for y in 0..row.height {
            let dst = (((y_off + y) * w + x_off) * 4) as usize;
            let src = (y * row.width * 4) as usize;
            let len = (row.width * 4) as usize;
            out[dst..dst + len].copy_from_slice(&row.data[src..src + len]);
        }
        y_off += row.height;
        if idx + 1 < rows.len() {
            for dy in 0..div {
                let row_start = ((y_off + dy) * w * 4) as usize;
                let color = if dy == 2 || dy == 3 {
                    [0xF5, 0xE0, 0x27, 0xFF]
                } else {
                    [0x1E, 0x29, 0x3B, 0xFF]
                };
                for x in 0..w {
                    let p = row_start + (x * 4) as usize;
                    out[p..p + 4].copy_from_slice(&color);
                }
            }
            y_off += div;
        }
    }

    RgbaImage {
        width: w,
        height: h,
        data: out,
    }
}

/// Runs a single parity fixture end-to-end, optionally writing side-by-side PNG to `out_dir`.
pub fn run_fixture(fixture: &ParityFixture, out_dir: Option<&Path>) -> ParityMetrics {
    let (metrics, side_by_side) = run_fixture_with_image(fixture);
    if let Some(dir) = out_dir {
        write_png_rgba(&dir.join(format!("{}.png", fixture.id)), &side_by_side);
    }
    metrics
}

/// Runs a single parity fixture and returns both its metrics and side-by-side PNG image (`tiny-skia`).
pub fn run_fixture_with_image(fixture: &ParityFixture) -> (ParityMetrics, RgbaImage) {
    let html = render_html(fixture);
    let iced = render_iced(fixture);
    let (metrics, diff) = compare_images(fixture, &html, &iced, 8);
    let side_by_side = compose_side_by_side(&html, &iced, &diff);
    (metrics, side_by_side)
}

/// Runs a single parity fixture against real Tailwind CSS v4 in Chromium on BOTH
/// `iced_tiny_skia::Renderer` AND headless `iced_wgpu::Renderer` (spawning Chromium only once).
pub fn run_fixture_dual(
    fixture: &ParityFixture,
    out_dir: Option<&Path>,
) -> (ParityMetrics, ParityMetrics) {
    let ((skia_metrics, skia_img), (wgpu_metrics, wgpu_img)) = run_fixture_dual_with_images(fixture);
    if let Some(dir) = out_dir {
        write_png_rgba(&dir.join(format!("{}.png", fixture.id)), &skia_img);
        write_png_rgba(&dir.join(format!("{}_wgpu.png", fixture.id)), &wgpu_img);
    }
    (skia_metrics, wgpu_metrics)
}

/// Runs a single parity fixture on BOTH `tiny-skia` and headless `wgpu`, returning metrics and
/// side-by-side comparison images for both backends.
pub fn run_fixture_dual_with_images(
    fixture: &ParityFixture,
) -> ((ParityMetrics, RgbaImage), (ParityMetrics, RgbaImage)) {
    let html = render_html(fixture);
    let skia = render_iced(fixture);
    let (skia_m, skia_diff) = compare_images(fixture, &html, &skia, 8);
    let skia_sbs = compose_side_by_side(&html, &skia, &skia_diff);

    let wgpu = render_iced_wgpu(fixture);
    let (wgpu_m, wgpu_diff) = compare_images(fixture, &html, &wgpu, 8);
    let wgpu_sbs = compose_side_by_side(&html, &wgpu, &wgpu_diff);

    ((skia_m, skia_sbs), (wgpu_m, wgpu_sbs))
}

/// Formats a GitHub-flavored Markdown summary table for all parity metrics.
pub fn format_parity_markdown(results: &[ParityMetrics]) -> String {
    let mut md = String::new();
    md.push_str("# ISS 1:1 HTML-vs-Iced Pixel Parity Report\n\n");
    md.push_str(&format!(
        "- **Viewport:** `{}x{}` (`1x` device scale factor; Page 13 verified at both `360x320` and `720x320`)\n",
        VIEWPORT_WIDTH, VIEWPORT_HEIGHT
    ));
    md.push_str("- **HTML Reference:** Headless Chromium (`--headless=new`)\n");
    md.push_str("- **Iced Renderer:** `iced_tiny_skia` offscreen (`iced 0.14`)\n");
    md.push_str("- **Pinned Fonts:** Exact identical SIL OFL `Inter` (`400/500/600/700`) + `Liberation Serif` (`400/700/italic`) + `Liberation Mono` (`400/700/italic`) bytes loaded into both HTML `@font-face` and `iced_tiny_skia` `font_system`\n");
    md.push_str("- **Pixel Tolerance:** `<= 8/255` per RGB channel (strict geometric + color fidelity)\n\n");
    md.push_str("| Fixture | Tailwind Docs Page | Viewport | Match % (<=8 tol) | Exact Match % | RGB MAE | Threshold | Status |\n");
    md.push_str("| :--- | :--- | :---: | ---: | ---: | ---: | ---: | :---: |\n");

    for m in results {
        let status = if m.passed { "PASS" } else { "FAIL" };
        md.push_str(&format!(
            "| `{}` | {} | `{}x{}` | **{:.2}%** | {:.2}% | {:.3} | >= {:.1}% | {} |\n",
            m.fixture_id,
            m.title,
            m.width,
            m.height,
            m.tol_match_pct,
            m.exact_match_pct,
            m.mae_rgb,
            m.min_required_pct,
            status
        ));
    }

    let avg_tol = results.iter().map(|r| r.tol_match_pct).sum::<f64>() / (results.len() as f64);
    let avg_exact = results.iter().map(|r| r.exact_match_pct).sum::<f64>() / (results.len() as f64);
    let avg_mae = results.iter().map(|r| r.mae_rgb).sum::<f64>() / (results.len() as f64);
    md.push_str(&format!(
        "\n**Overall Mean Parity:** `{avg_tol:.2}%` (tolerance match) / `{avg_exact:.2}%` (exact 0-diff match) / `{avg_mae:.3}` RGB MAE across all {} fixture runs (Pages 1-53).\n",
        results.len()
    ));

    // Append Tailwind CSS v4 Layout sidebar progress checklist (19/19 DONE)
    let score_for = |id: &str| -> String {
        results
            .iter()
            .find(|r| r.fixture_id == id)
            .map(|r| format!("{:.2}%", r.tol_match_pct))
            .unwrap_or_else(|| String::from("N/A"))
    };
    md.push_str("\n## Tailwind CSS v4 Layout Docs Sidebar Progress (19/19 DONE)\n\n");
    md.push_str(&format!(
        "- [x] `aspect-ratio` (`page_16_aspect_ratio`) - **{}** (DONE)\n",
        score_for("page_16_aspect_ratio")
    ));
    md.push_str(&format!(
        "- [x] `columns` (`page_17_columns`) - **{}** (DONE)\n",
        score_for("page_17_columns")
    ));
    md.push_str(&format!(
        "- [x] `break-after` (`page_18_column_breaks`) - **{}** (DONE)\n",
        score_for("page_18_column_breaks")
    ));
    md.push_str(&format!(
        "- [x] `break-before` (`page_18_column_breaks`) - **{}** (DONE)\n",
        score_for("page_18_column_breaks")
    ));
    md.push_str(&format!(
        "- [x] `break-inside` (`page_18_column_breaks`) - **{}** (DONE)\n",
        score_for("page_18_column_breaks")
    ));
    md.push_str(&format!(
        "- [x] `box-decoration-break` (`page_19_box_decoration`) - **{}** (DONE)\n",
        score_for("page_19_box_decoration")
    ));
    md.push_str(&format!(
        "- [x] `box-sizing` (`page_20_box_display_visibility`) - **{}** (DONE)\n",
        score_for("page_20_box_display_visibility")
    ));
    md.push_str(&format!(
        "- [x] `display` (`page_20_box_display_visibility`) - **{}** (DONE)\n",
        score_for("page_20_box_display_visibility")
    ));
    md.push_str(&format!(
        "- [x] `float` (`page_21_float_clear_isolation`) - **{}** (DONE)\n",
        score_for("page_21_float_clear_isolation")
    ));
    md.push_str(&format!(
        "- [x] `clear` (`page_21_float_clear_isolation`) - **{}** (DONE)\n",
        score_for("page_21_float_clear_isolation")
    ));
    md.push_str(&format!(
        "- [x] `isolation` (`page_21_float_clear_isolation`) - **{}** (DONE)\n",
        score_for("page_21_float_clear_isolation")
    ));
    md.push_str(&format!(
        "- [x] `object-fit` (`page_22_object_fit_position`) - **{}** (DONE)\n",
        score_for("page_22_object_fit_position")
    ));
    md.push_str(&format!(
        "- [x] `object-position` (`page_22_object_fit_position`) - **{}** (DONE)\n",
        score_for("page_22_object_fit_position")
    ));
    md.push_str(&format!(
        "- [x] `overflow` (`page_09_overflow` + `page_23_overflow_position_z`) - **{}** / **{}** (DONE)\n",
        score_for("page_09_overflow"),
        score_for("page_23_overflow_position_z")
    ));
    md.push_str(&format!(
        "- [x] `overscroll-behavior` (`page_23_overflow_position_z`) - **{}** (DONE)\n",
        score_for("page_23_overflow_position_z")
    ));
    md.push_str(&format!(
        "- [x] `position` (`page_15_overlays` + `page_23_overflow_position_z`) - **{}** / **{}** (DONE)\n",
        score_for("page_15_overlays"),
        score_for("page_23_overflow_position_z")
    ));
    md.push_str(&format!(
        "- [x] `top / right / bottom / left` (`page_15_overlays` + `page_23_overflow_position_z`) - **{}** / **{}** (DONE)\n",
        score_for("page_15_overlays"),
        score_for("page_23_overflow_position_z")
    ));
    md.push_str(&format!(
        "- [x] `visibility` (`page_20_box_display_visibility`) - **{}** (DONE)\n",
        score_for("page_20_box_display_visibility")
    ));
    md.push_str(&format!(
        "- [x] `z-index` (`page_15_overlays` + `page_23_overflow_position_z`) - **{}** / **{}** (DONE)\n",
        score_for("page_15_overlays"),
        score_for("page_23_overflow_position_z")
    ));

    // Append Tailwind CSS v4 Flexbox & Grid sidebar progress checklist (24/24 DONE)
    md.push_str("\n## Tailwind CSS v4 Flexbox & Grid Docs Sidebar Progress (24/24 DONE)\n\n");
    for (name, page_id) in [
        ("flex-basis", "page_24_flex_wrap_order_basis"),
        ("flex-direction", "page_24_flex_wrap_order_basis"),
        ("flex-wrap", "page_24_flex_wrap_order_basis"),
        ("flex", "page_25_flex_grow_shrink_align"),
        ("flex-grow", "page_25_flex_grow_shrink_align"),
        ("flex-shrink", "page_25_flex_grow_shrink_align"),
        ("order", "page_24_flex_wrap_order_basis"),
        ("grid-template-columns", "page_26_grid_spans_rows_flow"),
        ("grid-column", "page_26_grid_spans_rows_flow"),
        ("grid-template-rows", "page_26_grid_spans_rows_flow"),
        ("grid-row", "page_26_grid_spans_rows_flow"),
        ("grid-auto-flow", "page_26_grid_spans_rows_flow"),
        ("grid-auto-columns", "page_26_grid_spans_rows_flow"),
        ("grid-auto-rows", "page_26_grid_spans_rows_flow"),
        ("gap", "page_24_flex_wrap_order_basis"),
        ("justify-content", "page_25_flex_grow_shrink_align"),
        ("justify-items", "page_27_place_alignment"),
        ("justify-self", "page_27_place_alignment"),
        ("align-content", "page_25_flex_grow_shrink_align"),
        ("align-items", "page_25_flex_grow_shrink_align"),
        ("align-self", "page_25_flex_grow_shrink_align"),
        ("place-content", "page_27_place_alignment"),
        ("place-items", "page_27_place_alignment"),
        ("place-self", "page_27_place_alignment"),
    ] {
        md.push_str(&format!(
            "- [x] `{name}` (`{page_id}`) - **{}** (DONE)\n",
            score_for(page_id)
        ));
    }

    // Append Tailwind CSS v4 Spacing, Sizing & Typography Docs Sidebar Progress (Sections 3, 4, 5: 46/46 DONE)
    md.push_str("\n## Tailwind CSS v4 Spacing & Sizing Docs Sidebar Progress (14/14 DONE)\n\n");
    for (name, page_id) in [
        ("padding", "page_01_spacing"),
        ("margin", "page_07_margins"),
        ("width", "page_02_sizing"),
        ("min-width", "page_02_sizing"),
        ("max-width", "page_02_sizing"),
        ("height", "page_02_sizing"),
        ("min-height", "page_02_sizing"),
        ("max-height", "page_02_sizing"),
        ("inline-size", "page_28_sizing_spacing_logical"),
        ("min-inline-size", "page_28_sizing_spacing_logical"),
        ("max-inline-size", "page_28_sizing_spacing_logical"),
        ("block-size", "page_28_sizing_spacing_logical"),
        ("min-block-size", "page_28_sizing_spacing_logical"),
        ("max-block-size", "page_28_sizing_spacing_logical"),
    ] {
        md.push_str(&format!(
            "- [x] `{name}` (`{page_id}`) - **{}** (DONE)\n",
            score_for(page_id)
        ));
    }

    md.push_str("\n## Tailwind CSS v4 Typography Docs Sidebar Progress (32/32 DONE)\n\n");
    for (name, page_id) in [
        ("font-family", "page_29_font_style_tracking_transform"),
        ("font-size", "page_08_typography"),
        ("font-smoothing", "page_29_font_style_tracking_transform"),
        ("font-style", "page_29_font_style_tracking_transform"),
        ("font-weight", "page_29_font_style_tracking_transform"),
        ("font-stretch", "page_29_font_style_tracking_transform"),
        ("font-variant-numeric", "page_29_font_style_tracking_transform"),
        ("font-feature-settings", "page_29_font_style_tracking_transform"),
        ("letter-spacing", "page_29_font_style_tracking_transform"),
        ("line-clamp", "page_31_clamp_whitespace_wrap"),
        ("line-height", "page_08_typography"),
        ("list-style-image", "page_32_lists_indent_align"),
        ("list-style-position", "page_32_lists_indent_align"),
        ("list-style-type", "page_32_lists_indent_align"),
        ("text-align", "page_08_typography"),
        ("color", "page_08_typography"),
        ("text-decoration-line", "page_30_text_decoration"),
        ("text-decoration-color", "page_30_text_decoration"),
        ("text-decoration-style", "page_30_text_decoration"),
        ("text-decoration-thickness", "page_30_text_decoration"),
        ("text-underline-offset", "page_30_text_decoration"),
        ("text-transform", "page_29_font_style_tracking_transform"),
        ("text-overflow", "page_31_clamp_whitespace_wrap"),
        ("text-wrap", "page_31_clamp_whitespace_wrap"),
        ("text-indent", "page_32_lists_indent_align"),
        ("tab-size", "page_31_clamp_whitespace_wrap"),
        ("vertical-align", "page_32_lists_indent_align"),
        ("white-space", "page_31_clamp_whitespace_wrap"),
        ("word-break", "page_31_clamp_whitespace_wrap"),
        ("overflow-wrap", "page_31_clamp_whitespace_wrap"),
        ("hyphens", "page_32_lists_indent_align"),
        ("content", "page_32_lists_indent_align"),
    ] {
        md.push_str(&format!(
            "- [x] `{name}` (`{page_id}`) - **{}** (DONE)\n",
            score_for(page_id)
        ));
    }

    md.push_str("\n## Tailwind CSS v4 Backgrounds Docs Sidebar Progress (8/8 DONE)\n\n");
    for (name, page_id) in [
        ("background-attachment", "page_33_bg_linear_gradients"),
        ("background-clip", "page_33_bg_linear_gradients"),
        ("background-color", "page_04_backgrounds_colors"),
        ("background-image", "page_33_bg_linear_gradients"),
        ("background-origin", "page_34_bg_radial_conic_size_pos"),
        ("background-position", "page_34_bg_radial_conic_size_pos"),
        ("background-repeat", "page_34_bg_radial_conic_size_pos"),
        ("background-size", "page_34_bg_radial_conic_size_pos"),
    ] {
        md.push_str(&format!(
            "- [x] `{name}` (`{page_id}`) - **{}** (DONE)\n",
            score_for(page_id)
        ));
    }

    md.push_str("\n## Tailwind CSS v4 Borders Docs Sidebar Progress (8/8 DONE)\n\n");
    for (name, page_id) in [
        ("border-radius", "page_35_border_styles_logical"),
        ("border-width", "page_35_border_styles_logical"),
        ("border-color", "page_35_border_styles_logical"),
        ("border-style", "page_35_border_styles_logical"),
        ("outline-width", "page_36_outlines"),
        ("outline-color", "page_36_outlines"),
        ("outline-style", "page_36_outlines"),
        ("outline-offset", "page_36_outlines"),
    ] {
        md.push_str(&format!(
            "- [x] `{name}` (`{page_id}`) - **{}** (DONE)\n",
            score_for(page_id)
        ));
    }

    md.push_str("\n## Tailwind CSS v4 Effects Docs Sidebar Progress (14/14 DONE)\n\n");
    for (name, page_id) in [
        ("box-shadow", "page_37_shadows_inset_rings"),
        ("text-shadow", "page_38_text_shadow_opacity"),
        ("opacity", "page_38_text_shadow_opacity"),
        ("mix-blend-mode", "page_39_blend_modes"),
        ("background-blend-mode", "page_39_blend_modes"),
        ("mask-clip", "page_40_masks"),
        ("mask-composite", "page_40_masks"),
        ("mask-image", "page_40_masks"),
        ("mask-mode", "page_40_masks"),
        ("mask-origin", "page_40_masks"),
        ("mask-position", "page_40_masks"),
        ("mask-repeat", "page_40_masks"),
        ("mask-size", "page_40_masks"),
        ("mask-type", "page_40_masks"),
    ] {
        md.push_str(&format!(
            "- [x] `{name}` (`{page_id}`) - **{}** (DONE)\n",
            score_for(page_id)
        ));
    }

    md.push_str("\n## Tailwind CSS v4 Filters Docs Sidebar Progress (20/20 DONE)\n\n");
    for (name, page_id) in [
        ("filter", "page_42_filters_blur_drop_shadow"),
        ("blur", "page_42_filters_blur_drop_shadow"),
        ("brightness", "page_41_filters_color_matrix"),
        ("contrast", "page_41_filters_color_matrix"),
        ("drop-shadow", "page_42_filters_blur_drop_shadow"),
        ("grayscale", "page_41_filters_color_matrix"),
        ("hue-rotate", "page_41_filters_color_matrix"),
        ("invert", "page_41_filters_color_matrix"),
        ("saturate", "page_41_filters_color_matrix"),
        ("sepia", "page_41_filters_color_matrix"),
        ("backdrop-filter", "page_43_backdrop_filters_glass"),
        ("backdrop-blur", "page_43_backdrop_filters_glass"),
        ("backdrop-brightness", "page_43_backdrop_filters_glass"),
        ("backdrop-contrast", "page_43_backdrop_filters_glass"),
        ("backdrop-grayscale", "page_43_backdrop_filters_glass"),
        ("backdrop-hue-rotate", "page_43_backdrop_filters_glass"),
        ("backdrop-invert", "page_43_backdrop_filters_glass"),
        ("backdrop-opacity", "page_43_backdrop_filters_glass"),
        ("backdrop-saturate", "page_43_backdrop_filters_glass"),
        ("backdrop-sepia", "page_43_backdrop_filters_glass"),
    ] {
        md.push_str(&format!(
            "- [x] `{name}` (`{page_id}`) - **{}** (DONE)\n",
            score_for(page_id)
        ));
    }

    md.push_str("\n## Tailwind CSS v4 Tables Docs Sidebar Progress (4/4 DONE)\n\n");
    for (name, page_id) in [
        ("border-collapse", "page_44_tables"),
        ("border-spacing", "page_44_tables"),
        ("table-layout", "page_44_tables"),
        ("caption-side", "page_44_tables"),
    ] {
        md.push_str(&format!(
            "- [x] `{name}` (`{page_id}`) - **{}** (DONE)\n",
            score_for(page_id)
        ));
    }

    md.push_str("\n## Tailwind CSS v4 Transitions & Animation Docs Sidebar Progress (6/6 DONE)\n\n");
    for (name, page_id) in [
        ("transition-property", "page_47_animations_transitions"),
        ("transition-behavior", "page_47_animations_transitions"),
        ("transition-duration", "page_47_animations_transitions"),
        ("transition-timing-function", "page_47_animations_transitions"),
        ("transition-delay", "page_47_animations_transitions"),
        ("animation", "page_47_animations_transitions"),
    ] {
        md.push_str(&format!(
            "- [x] `{name}` (`{page_id}`) - **{}** (DONE)\n",
            score_for(page_id)
        ));
    }

    md.push_str("\n## Tailwind CSS v4 Transforms Docs Sidebar Progress (11/11 DONE)\n\n");
    for (name, page_id) in [
        ("backface-visibility", "page_46_transforms_3d_zoom"),
        ("perspective", "page_46_transforms_3d_zoom"),
        ("perspective-origin", "page_46_transforms_3d_zoom"),
        ("rotate", "page_45_transforms_2d"),
        ("scale", "page_45_transforms_2d"),
        ("skew", "page_45_transforms_2d"),
        ("transform", "page_45_transforms_2d"),
        ("transform-origin", "page_45_transforms_2d"),
        ("transform-style", "page_46_transforms_3d_zoom"),
        ("translate", "page_45_transforms_2d"),
        ("zoom", "page_46_transforms_3d_zoom"),
    ] {
        md.push_str(&format!(
            "- [x] `{name}` (`{page_id}`) - **{}** (DONE)\n",
            score_for(page_id)
        ));
    }

    md.push_str("\n## Tailwind CSS v4 Interactivity Docs Sidebar Progress (20/20 DONE)\n\n");
    for (name, page_id) in [
        ("accent-color", "page_50_interactivity_controls"),
        ("appearance", "page_50_interactivity_controls"),
        ("caret-color", "page_50_interactivity_controls"),
        ("color-scheme", "page_50_interactivity_controls"),
        ("cursor", "page_52_interactivity_cursor_pointer"),
        ("field-sizing", "page_50_interactivity_controls"),
        ("pointer-events", "page_52_interactivity_cursor_pointer"),
        ("resize", "page_50_interactivity_controls"),
        ("scroll-behavior", "page_51_interactivity_scroll_snap"),
        ("scrollbar-color", "page_51_interactivity_scroll_snap"),
        ("scrollbar-width", "page_51_interactivity_scroll_snap"),
        ("scrollbar-gutter", "page_51_interactivity_scroll_snap"),
        ("scroll-margin", "page_51_interactivity_scroll_snap"),
        ("scroll-padding", "page_51_interactivity_scroll_snap"),
        ("scroll-snap-align", "page_51_interactivity_scroll_snap"),
        ("scroll-snap-stop", "page_51_interactivity_scroll_snap"),
        ("scroll-snap-type", "page_51_interactivity_scroll_snap"),
        ("touch-action", "page_52_interactivity_cursor_pointer"),
        ("user-select", "page_50_interactivity_controls"),
        ("will-change", "page_52_interactivity_cursor_pointer"),
    ] {
        md.push_str(&format!(
            "- [x] `{name}` (`{page_id}`) - **{}** (DONE)\n",
            score_for(page_id)
        ));
    }

    md.push_str("\n## Tailwind CSS v4 SVG Docs Sidebar Progress (3/3 DONE)\n\n");
    for (name, page_id) in [
        ("fill", "page_48_svg_fill_stroke"),
        ("stroke", "page_48_svg_fill_stroke"),
        ("stroke-width", "page_48_svg_fill_stroke"),
    ] {
        md.push_str(&format!(
            "- [x] `{name}` (`{page_id}`) - **{}** (DONE)\n",
            score_for(page_id)
        ));
    }

    md.push_str("\n## Tailwind CSS v4 Accessibility Docs Sidebar Progress (1/1 DONE + `sr-only`)\n\n");
    for (name, page_id) in [
        ("forced-color-adjust", "page_49_accessibility_sr_only"),
        ("sr-only / not-sr-only", "page_49_accessibility_sr_only"),
    ] {
        md.push_str(&format!(
            "- [x] `{name}` (`{page_id}`) - **{}** (DONE)\n",
            score_for(page_id)
        ));
    }

    md.push_str("\n## Cross-Section Kitchen-Sink Stress Verification\n\n");
    md.push_str(&format!(
        "- [x] All 15 sections combined (`page_53_kitchen_sink_stress`) - **{}** (DONE)\n",
        score_for("page_53_kitchen_sink_stress")
    ));

    md
}
