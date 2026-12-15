//! Real live Rust Iced 0.14 + ISS WebAssembly interactive preview runtime.
//!
//! Drives Iced widgets (`Tree`, `Layout`, `Widget::update/mouse_interaction/draw`) and
//! `iced_tiny_skia::Renderer` directly into a persistent offscreen `tiny_skia::Pixmap`,
//! exposing a zero-copy RGBA8 buffer pointer for blitting onto an HTML5 2D `<canvas>`.
//! Zero `winit` / `wgpu` overhead, zero scroll hijacking, zero per-frame 1.5 MB copies,
//! and zero redundant rasterization when hover/widget state has not changed.

#![forbid(unsafe_code)]

pub mod demos;

use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::advanced::clipboard::{self, Clipboard};
use iced::advanced::layout::{Layout, Limits};
use iced::advanced::renderer::{self, Renderer as _};
use iced::advanced::widget::Tree;
use iced::advanced::Shell;
use iced::keyboard::{self, Key, Modifiers};
use iced::mouse::{self, Button, Cursor, Interaction};
use iced::{Event, Font, Pixels, Point, Rectangle, Size, Theme};
use iced_graphics::Viewport;
use iss::to_iced_color;
use wasm_bindgen::prelude::*;

use crate::demos::{DemoState, Msg};

static FAMILIES_SET: AtomicBool = AtomicBool::new(false);

/// Minimal no-op clipboard implementation for headless `Widget::update`.
struct NoopClipboard;

impl Clipboard for NoopClipboard {
    fn read(&self, _kind: clipboard::Kind) -> Option<String> {
        None
    }

    fn write(&mut self, _kind: clipboard::Kind, _contents: String) {}
}

/// Registers font bytes (Inter / Liberation Mono) into `iced_graphics`'s global `FontSystem`.
#[wasm_bindgen]
pub fn load_font(bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    if let Ok(mut fs) = iced_graphics::text::font_system().write() {
        fs.load_font(Cow::Owned(bytes.to_vec()));
        if !FAMILIES_SET.swap(true, Ordering::Relaxed) {
            fs.raw().db_mut().set_sans_serif_family("Inter");
            fs.raw().db_mut().set_monospace_family("Liberation Mono");
        }
    }
}

/// Maps Iced's real `mouse::Interaction` to a standard CSS cursor value.
pub fn interaction_to_css(interaction: Interaction) -> &'static str {
    match interaction {
        Interaction::None | Interaction::Idle => "default",
        Interaction::Hidden => "none",
        Interaction::ContextMenu => "context-menu",
        Interaction::Pointer => "pointer",
        Interaction::Grab => "grab",
        Interaction::Grabbing => "grabbing",
        Interaction::Text => "text",
        Interaction::Crosshair => "crosshair",
        Interaction::Progress => "progress",
        Interaction::Wait => "wait",
        Interaction::Alias => "alias",
        Interaction::NoDrop => "no-drop",
        Interaction::ResizingHorizontally => "ew-resize",
        Interaction::ResizingVertically => "ns-resize",
        Interaction::ResizingDiagonallyUp => "nesw-resize",
        Interaction::ResizingDiagonallyDown => "nwse-resize",
        Interaction::ResizingColumn => "col-resize",
        Interaction::ResizingRow => "row-resize",
        Interaction::AllScroll => "all-scroll",
        Interaction::NotAllowed => "not-allowed",
        Interaction::ZoomIn => "zoom-in",
        Interaction::ZoomOut => "zoom-out",
        Interaction::Cell => "cell",
        Interaction::Move => "move",
        Interaction::Copy => "copy",
        Interaction::Help => "help",
    }
}

#[inline]
fn fx_mix(h: u64, v: u64) -> u64 {
    (h.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95)
}

#[inline]
fn hash_rect(mut h: u64, r: Rectangle) -> u64 {
    h = fx_mix(h, u64::from(r.x.to_bits()));
    h = fx_mix(h, u64::from(r.y.to_bits()));
    h = fx_mix(h, u64::from(r.width.to_bits()));
    fx_mix(h, u64::from(r.height.to_bits()))
}

/// Walks the layout tree in microseconds to fingerprint the exact stack of widget bounds
/// currently under `cursor`. Moving the mouse within the same hovered widget or over empty
/// space produces the exact same hash and skips `Widget::draw` + software rasterization!
fn hash_hit_layout(layout: Layout<'_>, cursor: Cursor) -> u64 {
    fn walk(layout: Layout<'_>, pos: Point, depth: u64, h: &mut u64) {
        let b = layout.bounds();
        if !b.contains(pos) {
            return;
        }
        *h = fx_mix(*h, depth);
        *h = hash_rect(*h, b);
        for (i, child) in layout.children().enumerate() {
            walk(child, pos, depth.wrapping_mul(31).wrapping_add(i as u64 + 1), h);
        }
    }
    let Some(pos) = cursor.position() else {
        return 0;
    };
    let mut h = 0x243f_6a88_85a3_08d3u64;
    walk(layout, pos, 1, &mut h);
    h
}

/// Interactive Iced + ISS preview instance mounted onto a single HTML5 `<canvas>`.
#[wasm_bindgen]
pub struct PreviewApp {
    demo: DemoState,
    phys_width: u32,
    phys_height: u32,
    dpr: f32,
    cursor: Cursor,
    renderer: iced_tiny_skia::Renderer,
    tree: Option<Tree>,
    prev_layers: Vec<iced_tiny_skia::Layer>,
    /// Keeps strong `Arc` refs to the previous frame's `Paragraph`s alive until the next
    /// `damage::diff` finishes so `Weak::upgrade()` succeeds even when multi-pass flex layout
    /// triggers `Arc::make_mut` during measurement.
    prev_paragraphs: Vec<iced_graphics::text::Paragraph>,
    pixmap: tiny_skia::Pixmap,
    clip_mask: tiny_skia::Mask,
    rgba_buf: Vec<u8>,
    dirty_px: [u32; 4],
    dirty: bool,
    force_repaint: bool,
    last_hit_hash: u64,
    last_interaction: Interaction,
}

#[wasm_bindgen]
impl PreviewApp {
    /// Creates a new live interactive Iced + ISS preview for `demo_id`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        demo_id: &str,
        logical_width: u32,
        logical_height: u32,
        dpr: f32,
    ) -> Result<PreviewApp, JsValue> {
        let demo = DemoState::from_id(demo_id)
            .ok_or_else(|| JsValue::from_str(&format!("unknown ISS preview demo: {demo_id}")))?;
        let eff_dpr = dpr.clamp(0.25, 3.0);
        let lw = logical_width.max(1);
        let lh = logical_height.max(1);
        let pw = ((lw as f32) * eff_dpr).round().max(1.0) as u32;
        let ph = ((lh as f32) * eff_dpr).round().max(1.0) as u32;

        let pixmap = tiny_skia::Pixmap::new(pw, ph)
            .ok_or_else(|| JsValue::from_str("failed to allocate tiny-skia pixmap"))?;
        let clip_mask = tiny_skia::Mask::new(pw, ph)
            .ok_or_else(|| JsValue::from_str("failed to allocate tiny-skia clip mask"))?;

        Ok(Self {
            demo,
            phys_width: pw,
            phys_height: ph,
            dpr: eff_dpr,
            cursor: Cursor::Unavailable,
            renderer: iced_tiny_skia::Renderer::new(Font::with_name("Inter"), Pixels(16.0)),
            tree: None,
            prev_layers: Vec::new(),
            prev_paragraphs: Vec::new(),
            pixmap,
            clip_mask,
            rgba_buf: vec![0; (pw * ph * 4) as usize],
            dirty_px: [0, 0, pw, ph],
            dirty: true,
            force_repaint: true,
            last_hit_hash: u64::MAX,
            last_interaction: Interaction::None,
        })
    }

    /// Switches the active demo on this canvas (e.g. Hero tab switch).
    pub fn set_demo(&mut self, demo_id: &str) -> Result<(), JsValue> {
        let demo = DemoState::from_id(demo_id)
            .ok_or_else(|| JsValue::from_str(&format!("unknown ISS preview demo: {demo_id}")))?;
        self.demo = demo;
        self.renderer.reset(Rectangle::INFINITE);
        self.tree = None;
        self.prev_layers.clear();
        self.prev_paragraphs.clear();
        self.dirty = true;
        self.force_repaint = true;
        self.last_hit_hash = u64::MAX;
        self.last_interaction = Interaction::None;
        Ok(())
    }

    /// Resizes the logical viewport and physical backing buffer from integer logical dimensions.
    pub fn resize(&mut self, logical_width: u32, logical_height: u32, dpr: f32) {
        let eff_dpr = dpr.clamp(0.25, 3.0);
        let pw = ((logical_width.max(1) as f32) * eff_dpr).round().max(1.0) as u32;
        let ph = ((logical_height.max(1) as f32) * eff_dpr).round().max(1.0) as u32;
        self.resize_physical(pw, ph, eff_dpr);
    }

    /// Resizes directly to exact 1:1 physical display pixels `(phys_width, phys_height)` at
    /// `dpr` (supporting fractional HiDPI such as `1.25` / `1.5` with zero CSS resampling).
    pub fn resize_physical(&mut self, phys_width: u32, phys_height: u32, dpr: f32) {
        let pw = phys_width.max(1);
        let ph = phys_height.max(1);
        let eff_dpr = dpr.clamp(0.25, 3.0);
        if pw == self.phys_width
            && ph == self.phys_height
            && (eff_dpr - self.dpr).abs() < 0.001
        {
            return;
        }
        self.phys_width = pw;
        self.phys_height = ph;
        self.dpr = eff_dpr;
        self.reallocate_buffers();
        self.prev_layers.clear();
        self.prev_paragraphs.clear();
        self.dirty = true;
        self.force_repaint = true;
        self.last_hit_hash = u64::MAX;
    }

    pub fn physical_width(&self) -> u32 {
        self.phys_width
    }

    pub fn physical_height(&self) -> u32 {
        self.phys_height
    }

    pub fn logical_width(&self) -> f32 {
        (self.phys_width as f32) / self.dpr
    }

    pub fn logical_height(&self) -> f32 {
        (self.phys_height as f32) / self.dpr
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty || self.force_repaint
    }

    pub fn needs_tick(&self) -> bool {
        self.demo.needs_tick()
    }

    /// Lightweight bitmask describing live interactive widget states.
    pub fn state_mask(&self) -> u32 {
        self.demo.state_mask()
    }

    /// Switches the active landing look (`0..=4`: Daylight Glass, Midnight, WSS Carbon,
    /// Swiss Vermilion, Archival Paper) without rebuilding the canvas.
    pub fn set_look(&mut self, look_idx: u32) {
        if self.demo.set_look(look_idx) {
            self.dirty = true;
            self.force_repaint = true;
            self.last_hit_hash = u64::MAX;
        }
    }

    /// Applies a live `tw!()` class override to `landing-soft-static` or `landing-kibby-review`.
    /// Returns `true` when all classes parse cleanly, or `false` when a diagnostic is recorded
    /// (readable via `tw_diagnostic()`).
    pub fn set_tw_classes(&mut self, classes: &str) -> bool {
        let (ok, changed) = self.demo.set_tw_classes(classes);
        if changed {
            self.dirty = true;
            self.force_repaint = true;
            self.last_hit_hash = u64::MAX;
        }
        ok
    }

    /// Returns the most recent `iss::parse_classes` diagnostic message (empty string when valid).
    pub fn tw_diagnostic(&self) -> String {
        self.demo.tw_diagnostic().to_owned()
    }

    /// Updates the live backdrop blur radius (`0..=32` px) on `landing-glass-pass`.
    pub fn set_blur_px(&mut self, blur_px: u32) {
        if self.demo.set_blur_px(blur_px) {
            self.dirty = true;
            self.force_repaint = true;
            self.last_hit_hash = u64::MAX;
        }
    }

    /// Updates demo-specific runtime parameters (hero toggle mask, blur radius, deck state).
    pub fn set_params(&mut self, a: u32, b: u32) {
        if self.demo.set_params(a, b) {
            self.dirty = true;
            self.force_repaint = true;
            self.last_hit_hash = u64::MAX;
        }
    }

    /// Returns the CSS cursor name from the most recent rendered/checked frame.
    pub fn cursor(&self) -> String {
        interaction_to_css(self.last_interaction).to_owned()
    }

    /// Pointer to the persistent RGBA8 buffer in WASM linear memory (zero-copy view in JS).
    pub fn rgba_ptr(&self) -> *const u8 {
        self.rgba_buf.as_ptr()
    }

    /// Byte length of the persistent RGBA8 buffer (`physical_width * physical_height * 4`).
    pub fn rgba_len(&self) -> usize {
        self.rgba_buf.len()
    }

    /// Dirty physical sub-rectangle written by the last `render_frame()` call.
    pub fn dirty_x(&self) -> u32 {
        self.dirty_px[0]
    }
    pub fn dirty_y(&self) -> u32 {
        self.dirty_px[1]
    }
    pub fn dirty_w(&self) -> u32 {
        self.dirty_px[2]
    }
    pub fn dirty_h(&self) -> u32 {
        self.dirty_px[3]
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) {
        let pos = Point::new(x, y);
        self.cursor = Cursor::Available(pos);
        self.dispatch_event(Event::Mouse(mouse::Event::CursorMoved { position: pos }), false);
    }

    pub fn pointer_down(&mut self, x: f32, y: f32, button: u8) {
        let pos = Point::new(x, y);
        self.cursor = Cursor::Available(pos);
        let btn = match button {
            1 => Button::Middle,
            2 => Button::Right,
            _ => Button::Left,
        };
        self.dispatch_event(Event::Mouse(mouse::Event::ButtonPressed(btn)), true);
    }

    pub fn pointer_up(&mut self, x: f32, y: f32, button: u8) {
        let pos = Point::new(x, y);
        self.cursor = Cursor::Available(pos);
        let btn = match button {
            1 => Button::Middle,
            2 => Button::Right,
            _ => Button::Left,
        };
        self.dispatch_event(Event::Mouse(mouse::Event::ButtonReleased(btn)), true);
    }

    pub fn pointer_leave(&mut self) {
        self.cursor = Cursor::Unavailable;
        self.dispatch_event(Event::Mouse(mouse::Event::CursorLeft), false);
    }

    pub fn key_down(
        &mut self,
        key_name: &str,
        text: &str,
        ctrl: bool,
        shift: bool,
        alt: bool,
        meta: bool,
    ) {
        let mut mods = Modifiers::empty();
        if ctrl {
            mods.insert(Modifiers::CTRL);
        }
        if shift {
            mods.insert(Modifiers::SHIFT);
        }
        if alt {
            mods.insert(Modifiers::ALT);
        }
        if meta {
            mods.insert(Modifiers::LOGO);
        }

        if key_name == "Tab" && self.demo.handle_tab(shift) {
            self.dirty = true;
            self.force_repaint = true;
            self.last_hit_hash = u64::MAX;
            return;
        }

        let key = match key_name {
            "Backspace" => Key::Named(keyboard::key::Named::Backspace),
            "Delete" => Key::Named(keyboard::key::Named::Delete),
            "Enter" => Key::Named(keyboard::key::Named::Enter),
            "Escape" => Key::Named(keyboard::key::Named::Escape),
            "Tab" => Key::Named(keyboard::key::Named::Tab),
            "ArrowLeft" => Key::Named(keyboard::key::Named::ArrowLeft),
            "ArrowRight" => Key::Named(keyboard::key::Named::ArrowRight),
            "ArrowUp" => Key::Named(keyboard::key::Named::ArrowUp),
            "ArrowDown" => Key::Named(keyboard::key::Named::ArrowDown),
            "Home" => Key::Named(keyboard::key::Named::Home),
            "End" => Key::Named(keyboard::key::Named::End),
            " " => Key::Named(keyboard::key::Named::Space),
            s if s.chars().count() == 1 => Key::Character(s.into()),
            _ => Key::Unidentified,
        };

        let typed = if !text.is_empty() && !ctrl && !alt && !meta {
            Some(text.into())
        } else {
            None
        };

        self.dispatch_event(
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: key.clone(),
                modified_key: key,
                physical_key: keyboard::key::Physical::Unidentified(
                    keyboard::key::NativeCode::Unidentified,
                ),
                location: keyboard::Location::Standard,
                modifiers: mods,
                text: typed,
                repeat: false,
            }),
            true,
        );
    }

    /// Advances running animations (e.g. `Now Playing` progress bar). Returns `true` if dirty.
    pub fn tick(&mut self, dt_ms: f32) -> bool {
        if self.demo.tick(dt_ms.clamp(0.0, 120.0)) {
            self.dirty = true;
            self.force_repaint = true;
            true
        } else {
            false
        }
    }

    /// Renders into the persistent `rgba_buf` ONLY if hovered bounds, cursor, widget state, or
    /// drawn primitives actually changed since the previous paint. Returns `true` if new pixels
    /// were written and JS should blit `rgba_ptr()`/`rgba_len()` via `putImageData`.
    pub fn render_frame(&mut self) -> bool {
        if !self.dirty && !self.force_repaint {
            return false;
        }
        let viewport = self.viewport();
        let log_size = viewport.logical_size();
        let vp_rect = Rectangle::with_size(log_size);
        let limits = Limits::new(Size::ZERO, log_size);

        let mut elem = self.demo.view();
        let mut tree = match self.tree.take() {
            Some(mut t) => {
                t.diff(&elem);
                t
            }
            None => Tree::new(&elem),
        };
        let node = elem.as_widget_mut().layout(&mut tree, &self.renderer, &limits);
        let layout = Layout::new(&node);

        let hit_hash = hash_hit_layout(layout, self.cursor);
        let interaction = elem.as_widget().mouse_interaction(
            &tree,
            layout,
            self.cursor,
            &vp_rect,
            &self.renderer,
        );
        let prev_interaction = self.last_interaction;
        self.last_interaction = interaction;
        self.dirty = false;

        // Ultra-fast skip when mouse moved over the exact same widget stack & cursor with no
        // state mutations: skips `Widget::draw`, backdrop/blur passes, rasterization, and blit!
        if !self.force_repaint && hit_hash == self.last_hit_hash && interaction == prev_interaction {
            self.tree = Some(tree);
            return false;
        }
        self.last_hit_hash = hit_hash;

        // Iced 0.14 native controls (`Button`, `Checkbox`, `TextInput`, `Scrollable`) compute
        // their active/hovered/pressed/focused status on `Window::RedrawRequested` before `draw`.
        let mut redraw_msgs = Vec::new();
        let mut redraw_shell = Shell::new(&mut redraw_msgs);
        let mut clipboard = NoopClipboard;
        elem.as_widget_mut().update(
            &mut tree,
            &Event::Window(iced::window::Event::RedrawRequested(
                iced::time::Instant::now(),
            )),
            layout,
            self.cursor,
            &self.renderer,
            &mut clipboard,
            &mut redraw_shell,
            &vp_rect,
        );

        // CRITICAL: Always reset the tiny-skia layer stack before `Widget::draw` so primitives,
        // semi-transparent surfaces, and raster blur images never accumulate across frames.
        self.renderer.reset(vp_rect);

        let dpr = self.dpr;
        let iced_theme = if self.demo.is_dark() {
            Theme::Dark
        } else {
            Theme::Light
        };
        iss::with_render_scale(dpr, || {
            elem.as_widget().draw(
                &tree,
                &mut self.renderer,
                &iced_theme,
                &renderer::Style::default(),
                layout,
                self.cursor,
                &vp_rect,
            );
        });
        self.tree = Some(tree);

        let pw = self.pixmap.width();
        let ph = self.pixmap.height();

        let (damage_logical, px_x0, px_y0, px_x1, px_y1, full_clear) = if self.prev_layers.is_empty()
        {
            let curr_layers = self.renderer.layers();
            self.prev_paragraphs = Self::collect_paragraphs(curr_layers);
            self.prev_layers = curr_layers.to_vec();
            (vp_rect, 0u32, 0u32, pw, ph, true)
        } else {
            let curr_layers = self.renderer.layers();
            let raw_damage = iced_graphics::damage::diff(
                &self.prev_layers,
                curr_layers,
                |layer| vec![layer.bounds],
                iced_tiny_skia::Layer::damage,
            );
            if raw_damage.is_empty() {
                self.force_repaint = false;
                return false;
            }
            let mut min_x = f32::INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            for r in &raw_damage {
                if let Some(inter) = r.intersection(&vp_rect) {
                    min_x = min_x.min(inter.x);
                    min_y = min_y.min(inter.y);
                    max_x = max_x.max(inter.x + inter.width);
                    max_y = max_y.max(inter.y + inter.height);
                }
            }
            if !min_x.is_finite() || max_x <= min_x || max_y <= min_y {
                self.force_repaint = false;
                return false;
            }
            // Pad by 8 logical px to cover border AA and small native quad shadows.
            let pad = 8.0_f32;
            let lx0 = (min_x - pad).max(0.0);
            let ly0 = (min_y - pad).max(0.0);
            let lx1 = (max_x + pad).min(log_size.width);
            let ly1 = (max_y + pad).min(log_size.height);

            let x0 = (lx0 * dpr).floor().max(0.0) as u32;
            let y0 = (ly0 * dpr).floor().max(0.0) as u32;
            let x1 = (lx1 * dpr).ceil().min(pw as f32) as u32;
            let y1 = (ly1 * dpr).ceil().min(ph as f32) as u32;
            if x1 <= x0 || y1 <= y0 {
                self.force_repaint = false;
                return false;
            }
            let aligned = Rectangle {
                x: (x0 as f32) / dpr,
                y: (y0 as f32) / dpr,
                width: ((x1 - x0) as f32) / dpr,
                height: ((y1 - y0) as f32) / dpr,
            };
            self.prev_paragraphs = Self::collect_paragraphs(curr_layers);
            self.prev_layers = curr_layers.to_vec();
            (aligned, x0, y0, x1, y1, false)
        };
        self.force_repaint = false;
        self.dirty_px = [px_x0, px_y0, px_x1 - px_x0, px_y1 - px_y0];

        let bg = to_iced_color(self.demo.canvas_bg());
        if full_clear {
            self.pixmap.fill(tiny_skia::Color::TRANSPARENT);
        }
        self.renderer.draw(
            &mut self.pixmap.as_mut(),
            &mut self.clip_mask,
            &viewport,
            &[damage_logical],
            bg,
        );
        iss::end_text_frame();

        // Un-premultiply ONLY the damaged physical sub-rectangle from tiny-skia BGRA into straight
        // RGBA8 inside `self.rgba_buf` (zero heap allocations, integer reciprocal LUT).
        const UNPREMUL_LUT: [u32; 256] = {
            let mut lut = [0u32; 256];
            let mut a = 1u32;
            while a < 256 {
                lut[a as usize] = (255 * 256 + a / 2) / a;
                a += 1;
            }
            lut
        };
        let src = self.pixmap.data();
        if self.rgba_buf.len() != src.len() {
            self.rgba_buf.resize(src.len(), 0);
        }
        let row_bytes = (pw as usize) * 4;
        let col_start = (px_x0 as usize) * 4;
        let col_end = (px_x1 as usize) * 4;
        let opaque_bg = bg.a >= 0.999;
        for y in (px_y0 as usize)..(px_y1 as usize) {
            let row_off = y * row_bytes;
            let src_row = &src[row_off + col_start..row_off + col_end];
            let dst_row = &mut self.rgba_buf[row_off + col_start..row_off + col_end];
            if opaque_bg {
                for (dst, px) in dst_row.chunks_exact_mut(4).zip(src_row.chunks_exact(4)) {
                    dst[0] = px[2];
                    dst[1] = px[1];
                    dst[2] = px[0];
                    dst[3] = 255;
                }
            } else {
                for (dst, px) in dst_row.chunks_exact_mut(4).zip(src_row.chunks_exact(4)) {
                    let [b, g, r, a] = [px[0], px[1], px[2], px[3]];
                    if a == 255 {
                        dst[0] = r;
                        dst[1] = g;
                        dst[2] = b;
                        dst[3] = 255;
                    } else if a == 0 {
                        dst[0] = 0;
                        dst[1] = 0;
                        dst[2] = 0;
                        dst[3] = 0;
                    } else {
                        let scale = UNPREMUL_LUT[a as usize];
                        dst[0] = ((u32::from(r) * scale + 128) >> 8).min(255) as u8;
                        dst[1] = ((u32::from(g) * scale + 128) >> 8).min(255) as u8;
                        dst[2] = ((u32::from(b) * scale + 128) >> 8).min(255) as u8;
                        dst[3] = a;
                    }
                }
            }
        }
        true
    }
}

impl PreviewApp {
    /// Creates a `PreviewApp` on native targets (tests and build-time poster generation) without
    /// constructing a `JsValue` error.
    pub fn new_native(
        demo_id: &str,
        logical_width: u32,
        logical_height: u32,
        dpr: f32,
    ) -> Result<PreviewApp, String> {
        let demo = DemoState::from_id(demo_id)
            .ok_or_else(|| format!("unknown ISS preview demo: {demo_id}"))?;
        let eff_dpr = dpr.clamp(0.25, 3.0);
        let lw = logical_width.max(1);
        let lh = logical_height.max(1);
        let pw = ((lw as f32) * eff_dpr).round().max(1.0) as u32;
        let ph = ((lh as f32) * eff_dpr).round().max(1.0) as u32;

        let pixmap = tiny_skia::Pixmap::new(pw, ph)
            .ok_or_else(|| String::from("failed to allocate tiny-skia pixmap"))?;
        let clip_mask = tiny_skia::Mask::new(pw, ph)
            .ok_or_else(|| String::from("failed to allocate tiny-skia clip mask"))?;

        Ok(Self {
            demo,
            phys_width: pw,
            phys_height: ph,
            dpr: eff_dpr,
            cursor: Cursor::Unavailable,
            renderer: iced_tiny_skia::Renderer::new(Font::with_name("Inter"), Pixels(16.0)),
            tree: None,
            prev_layers: Vec::new(),
            prev_paragraphs: Vec::new(),
            pixmap,
            clip_mask,
            rgba_buf: vec![0; (pw * ph * 4) as usize],
            dirty_px: [0, 0, pw, ph],
            dirty: true,
            force_repaint: true,
            last_hit_hash: u64::MAX,
            last_interaction: Interaction::None,
        })
    }

    /// Returns the rendered straight-RGBA8 pixel buffer (`physical_width * physical_height * 4`).
    pub fn rgba_pixels(&self) -> &[u8] {
        &self.rgba_buf
    }

    fn collect_paragraphs(
        layers: &[iced_tiny_skia::Layer],
    ) -> Vec<iced_graphics::text::Paragraph> {
        let mut out = Vec::new();
        for l in layers {
            for item in &l.text {
                for t in item.as_slice() {
                    if let iced_graphics::text::Text::Paragraph { paragraph, .. } = t {
                        if let Some(p) = paragraph.upgrade() {
                            out.push(p);
                        }
                    }
                }
            }
        }
        out
    }

    fn reallocate_buffers(&mut self) {
        let pw = self.phys_width;
        let ph = self.phys_height;
        if let (Some(pm), Some(cm)) = (tiny_skia::Pixmap::new(pw, ph), tiny_skia::Mask::new(pw, ph))
        {
            self.pixmap = pm;
            self.clip_mask = cm;
            self.rgba_buf.resize((pw * ph * 4) as usize, 0);
            self.dirty_px = [0, 0, pw, ph];
        }
    }

    fn viewport(&self) -> Viewport {
        Viewport::with_physical_size(
            Size::new(self.phys_width, self.phys_height),
            self.dpr,
        )
    }

    fn dispatch_event(&mut self, event: Event, force_if_captured: bool) {
        let log_size = self.viewport().logical_size();
        let vp_rect = Rectangle::with_size(log_size);
        let limits = Limits::new(Size::ZERO, log_size);
        let mut messages: Vec<Msg> = Vec::new();
        let mut clipboard = NoopClipboard;

        let mut elem = self.demo.view();
        let mut tree = match self.tree.take() {
            Some(mut t) => {
                t.diff(&elem);
                t
            }
            None => Tree::new(&elem),
        };
        let node = elem.as_widget_mut().layout(&mut tree, &self.renderer, &limits);
        let captured = {
            let mut shell = Shell::new(&mut messages);
            elem.as_widget_mut().update(
                &mut tree,
                &event,
                Layout::new(&node),
                self.cursor,
                &self.renderer,
                &mut clipboard,
                &mut shell,
                &vp_rect,
            );
            shell.is_event_captured()
        };
        self.tree = Some(tree);
        drop(elem);

        let had_messages = !messages.is_empty();
        for msg in messages {
            self.demo.update(msg);
        }

        self.dirty = true;
        if had_messages || (force_if_captured && captured) {
            self.force_repaint = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demos::landing::{HERO_TOK_ALL, HERO_TOK_BLUR, HERO_TOK_RADIUS, HERO_TOK_SCALE};

    #[test]
    fn landing_all_5_demos_render_and_switch_all_5_looks() {
        for (demo_id, w, h) in [
            ("landing-soft-static", 480, 320),
            ("landing-notif-deck", 480, 340),
            ("landing-glass-pass", 480, 320),
            ("landing-releases-panel", 480, 360),
            ("landing-kibby-review", 480, 320),
        ] {
            let mut app = PreviewApp::new(demo_id, w, h, 2.0).expect("init landing demo");
            assert_eq!(app.physical_width(), w * 2);
            assert_eq!(app.physical_height(), h * 2);
            assert!(app.render_frame());
            let mut prev = app.rgba_buf.clone();

            for look in 1..5 {
                app.set_look(look);
                assert!(app.render_frame());
                assert_ne!(
                    app.rgba_buf, prev,
                    "{demo_id}: switching to look {look} must change rendered pixels"
                );
                prev = app.rgba_buf.clone();
            }
        }
    }

    #[test]
    fn landing_soft_static_toggles_and_class_override_change_pixels() {
        let mut app = PreviewApp::new("landing-soft-static", 480, 320, 1.0)
            .expect("init landing-soft-static");
        assert!(app.render_frame());
        let base = app.rgba_buf.clone();

        // Toggle backdrop-blur-xl and scale-105 off via bitmask
        app.set_params(HERO_TOK_ALL & !HERO_TOK_BLUR & !HERO_TOK_SCALE, 0);
        assert!(app.render_frame());
        assert_ne!(app.rgba_buf, base, "toggling blur & scale must change pixels");

        // Toggle rounded-3xl off
        let step1 = app.rgba_buf.clone();
        app.set_params(HERO_TOK_ALL & !HERO_TOK_RADIUS, 0);
        assert!(app.render_frame());
        assert_ne!(app.rgba_buf, step1, "toggling radius must change pixels");

        // Live tw!() class override with valid classes and typo diagnostic
        assert!(app.set_tw_classes(
            "w-full p-6 rounded-none bg-(--color-card)/90 shadow-none text-(--color-ink)"
        ));
        assert!(app.tw_diagnostic().is_empty());
        assert!(app.render_frame());

        assert!(!app.set_tw_classes("w-full roundd-xl"));
        assert!(
            app.tw_diagnostic().contains("rounded-xl"),
            "expected typo suggestion in diagnostic, got: {}",
            app.tw_diagnostic()
        );
    }

    #[test]
    fn landing_glass_pass_live_blur_radius_changes_pixels() {
        let mut app = PreviewApp::new("landing-glass-pass", 480, 320, 1.0)
            .expect("init landing-glass-pass");
        assert!(app.render_frame());
        let blur_24 = app.rgba_buf.clone();

        app.set_blur_px(0);
        assert_eq!(app.state_mask(), 0);
        assert!(app.render_frame());
        assert_ne!(app.rgba_buf, blur_24, "setting blur to 0px must change pixels");

        let blur_0 = app.rgba_buf.clone();
        app.set_blur_px(12);
        assert_eq!(app.state_mask(), 12);
        assert!(app.render_frame());
        assert_ne!(app.rgba_buf, blur_0, "setting blur to 12px must change pixels");
    }

    #[test]
    fn landing_notif_deck_interactive_click_shuffle_and_expand() {
        let mut app = PreviewApp::new("landing-notif-deck", 480, 340, 1.0)
            .expect("init landing-notif-deck");
        assert!(app.render_frame());
        assert_eq!(app.state_mask(), 0);
        let initial = app.rgba_buf.clone();

        // Click "Expand deck" pill at top-right (x=420, y=28)
        app.pointer_move(420.0, 28.0);
        app.pointer_down(420.0, 28.0, 0);
        app.pointer_up(420.0, 28.0, 0);
        assert!(app.render_frame());
        assert_ne!(
            app.state_mask() & (1 << 4),
            0,
            "clicking Expand deck must toggle expanded bit"
        );
        assert_ne!(app.rgba_buf, initial, "expanding deck must change pixels");

        // Click top notification card (x=240, y=80) to shuffle front card
        let expanded_px = app.rgba_buf.clone();
        app.pointer_move(240.0, 80.0);
        app.pointer_down(240.0, 80.0, 0);
        app.pointer_up(240.0, 80.0, 0);
        assert!(app.render_frame());
        assert_eq!(
            app.state_mask() & 0x3,
            1,
            "clicking top card must advance front_idx from 0 to 1"
        );
        assert_ne!(app.rgba_buf, expanded_px, "shuffling deck must change pixels");
    }

    #[test]
    fn landing_kibby_review_live_tw_override_and_dead_v2_pruned() {
        // Verify all 7 dead v2 landing demos are pruned (check DemoState directly on native host
        // since JsValue::from_str is wasm32-only).
        for dead in [
            "now-playing",
            "command-bar",
            "audio-mixer",
            "landing-states",
            "landing-glass",
            "landing-theme-dark",
            "landing-theme-light",
        ] {
            assert!(
                DemoState::from_id(dead).is_none(),
                "dead v2 demo `{dead}` must be pruned"
            );
        }

        let mut app = PreviewApp::new("landing-kibby-review", 480, 320, 1.0)
            .expect("init landing-kibby-review");
        assert!(app.render_frame());
        let base = app.rgba_buf.clone();

        assert!(app.set_tw_classes(
            "w-[340px] p-10 rounded-none bg-(--color-card)/90 text-(--color-ink) shadow-none"
        ));
        assert!(app.tw_diagnostic().is_empty());
        assert!(app.render_frame());
        assert_ne!(app.rgba_buf, base, "live tw!() override must repaint Kibby review card");

        assert!(!app.set_tw_classes("bg-znc-900"));
        assert!(
            app.tw_diagnostic().contains("bg-zinc-900"),
            "expected typo suggestion, got: {}",
            app.tw_diagnostic()
        );
    }

    #[test]
    fn docs_all_12_demos_render_and_switch_all_5_looks() {
        for (demo_id, w, h) in [
            ("vault-card", 680, 224),
            ("guide-native-tw", 680, 236),
            ("concepts-states", 680, 248),
            ("concepts-dark-mode", 680, 248),
            ("concepts-theme-vars", 680, 224),
            ("util-background-color", 680, 244),
            ("util-box-shadow", 680, 248),
            ("util-opacity", 680, 244),
            ("util-backdrop-blur", 680, 252),
            ("util-rotate", 680, 252),
            ("util-scale", 680, 252),
            ("util-cursor", 680, 236),
        ] {
            let mut app = PreviewApp::new_native(demo_id, w, h, 2.0).expect("init docs demo");
            assert_eq!(app.physical_width(), w * 2);
            assert_eq!(app.physical_height(), h * 2);
            assert!(app.render_frame());
            let mut prev = app.rgba_pixels().to_vec();

            for look in 1..5 {
                app.set_look(look);
                assert!(app.render_frame());
                assert_ne!(
                    app.rgba_pixels(),
                    prev.as_slice(),
                    "{demo_id}: switching to look {look} must change rendered pixels"
                );
                prev = app.rgba_pixels().to_vec();
            }
        }
    }
}
