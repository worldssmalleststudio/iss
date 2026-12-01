//! Real live Rust Iced 0.13 + ISS WebAssembly interactive preview runtime.
//!
//! Drives `iced_runtime::UserInterface` + `iced_tiny_skia::Renderer` directly into
//! an offscreen `tiny_skia::Pixmap` and returns RGBA8 bytes for blitting onto an
//! HTML5 2D `<canvas>`. Zero `winit` / `wgpu` overhead, zero scroll hijacking,
//! and zero idle CPU when no animation is active.

pub mod demos;

use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::advanced::clipboard::{self, Clipboard};
use iced::advanced::renderer;
use iced::keyboard::{self, Key, Modifiers};
use iced::mouse::{self, Button, Cursor, Interaction};
use iced::{Event, Font, Pixels, Point, Rectangle, Size, Theme};
use iced_graphics::Viewport;
use iced_runtime::user_interface::{Cache, UserInterface};
use iss::to_iced_color;
use wasm_bindgen::prelude::*;

use crate::demos::{DemoState, Msg};

static FAMILIES_SET: AtomicBool = AtomicBool::new(false);

/// Minimal no-op clipboard implementation for headless `UserInterface::update`.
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
        Interaction::Pointer => "pointer",
        Interaction::Grab => "grab",
        Interaction::Grabbing => "grabbing",
        Interaction::Text => "text",
        Interaction::Crosshair => "crosshair",
        Interaction::Working => "progress",
        Interaction::ResizingHorizontally => "ew-resize",
        Interaction::ResizingVertically => "ns-resize",
        Interaction::ResizingDiagonallyUp => "nesw-resize",
        Interaction::ResizingDiagonallyDown => "nwse-resize",
        Interaction::NotAllowed => "not-allowed",
        Interaction::ZoomIn => "zoom-in",
        Interaction::ZoomOut => "zoom-out",
        Interaction::Cell => "cell",
        Interaction::Move => "move",
        Interaction::Copy => "copy",
        Interaction::Help => "help",
    }
}

/// Interactive Iced + ISS preview instance mounted onto a single HTML5 `<canvas>`.
#[wasm_bindgen]
pub struct PreviewApp {
    demo: DemoState,
    logical_width: u32,
    logical_height: u32,
    dpr: f32,
    cursor: Cursor,
    renderer: iced_tiny_skia::Renderer,
    cache: Option<Cache>,
    pixmap: tiny_skia::Pixmap,
    clip_mask: tiny_skia::Mask,
    rgba_buf: Vec<u8>,
    dirty: bool,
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
        let dpr = dpr.clamp(1.0, 2.0);
        let lw = logical_width.max(1);
        let lh = logical_height.max(1);
        let pw = ((lw as f32) * dpr).round().max(1.0) as u32;
        let ph = ((lh as f32) * dpr).round().max(1.0) as u32;

        let pixmap = tiny_skia::Pixmap::new(pw, ph)
            .ok_or_else(|| JsValue::from_str("failed to allocate tiny-skia pixmap"))?;
        let clip_mask = tiny_skia::Mask::new(pw, ph)
            .ok_or_else(|| JsValue::from_str("failed to allocate tiny-skia clip mask"))?;

        Ok(Self {
            demo,
            logical_width: lw,
            logical_height: lh,
            dpr,
            cursor: Cursor::Unavailable,
            renderer: iced_tiny_skia::Renderer::new(Font::with_name("Inter"), Pixels(16.0)),
            cache: Some(Cache::new()),
            pixmap,
            clip_mask,
            rgba_buf: vec![0; (pw * ph * 4) as usize],
            dirty: true,
            last_interaction: Interaction::None,
        })
    }

    /// Switches the active demo on this canvas (e.g. Hero tab switch).
    pub fn set_demo(&mut self, demo_id: &str) -> Result<(), JsValue> {
        let demo = DemoState::from_id(demo_id)
            .ok_or_else(|| JsValue::from_str(&format!("unknown ISS preview demo: {demo_id}")))?;
        self.demo = demo;
        self.cache = Some(Cache::new());
        self.dirty = true;
        self.last_interaction = Interaction::None;
        Ok(())
    }

    /// Resizes the logical viewport and physical backing buffer.
    pub fn resize(&mut self, logical_width: u32, logical_height: u32, dpr: f32) {
        let lw = logical_width.max(1);
        let lh = logical_height.max(1);
        let dpr = dpr.clamp(1.0, 2.0);
        if lw == self.logical_width && lh == self.logical_height && (dpr - self.dpr).abs() < 0.01 {
            return;
        }
        self.logical_width = lw;
        self.logical_height = lh;
        self.dpr = dpr;
        let pw = self.physical_width();
        let ph = self.physical_height();
        if let (Some(pm), Some(cm)) = (tiny_skia::Pixmap::new(pw, ph), tiny_skia::Mask::new(pw, ph))
        {
            self.pixmap = pm;
            self.clip_mask = cm;
            self.rgba_buf.resize((pw * ph * 4) as usize, 0);
        }
        self.dirty = true;
    }

    pub fn physical_width(&self) -> u32 {
        ((self.logical_width as f32) * self.dpr).round().max(1.0) as u32
    }

    pub fn physical_height(&self) -> u32 {
        ((self.logical_height as f32) * self.dpr).round().max(1.0) as u32
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn needs_tick(&self) -> bool {
        self.demo.needs_tick()
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) -> String {
        let pos = Point::new(x, y);
        self.cursor = Cursor::Available(pos);
        self.dispatch_event(Event::Mouse(mouse::Event::CursorMoved { position: pos }))
    }

    pub fn pointer_down(&mut self, x: f32, y: f32, button: u8) -> String {
        let pos = Point::new(x, y);
        self.cursor = Cursor::Available(pos);
        let btn = match button {
            1 => Button::Middle,
            2 => Button::Right,
            _ => Button::Left,
        };
        self.dispatch_event(Event::Mouse(mouse::Event::ButtonPressed(btn)))
    }

    pub fn pointer_up(&mut self, x: f32, y: f32, button: u8) -> String {
        let pos = Point::new(x, y);
        self.cursor = Cursor::Available(pos);
        let btn = match button {
            1 => Button::Middle,
            2 => Button::Right,
            _ => Button::Left,
        };
        self.dispatch_event(Event::Mouse(mouse::Event::ButtonReleased(btn)))
    }

    pub fn pointer_leave(&mut self) -> String {
        self.cursor = Cursor::Unavailable;
        self.dispatch_event(Event::Mouse(mouse::Event::CursorLeft))
    }

    pub fn key_down(
        &mut self,
        key_name: &str,
        text: &str,
        ctrl: bool,
        shift: bool,
        alt: bool,
        meta: bool,
    ) -> String {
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

        self.dispatch_event(Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: mods,
            text: typed,
        }))
    }

    /// Advances running animations (e.g. `Now Playing` progress bar). Returns `true` if dirty.
    pub fn tick(&mut self, dt_ms: f32) -> bool {
        if self.demo.tick(dt_ms.clamp(0.0, 120.0)) {
            self.dirty = true;
            true
        } else {
            false
        }
    }

    /// Renders the current Iced + ISS frame into RGBA8 bytes ready for `ImageData`.
    pub fn render_rgba(&mut self) -> Vec<u8> {
        let viewport = self.viewport();
        let cache = self.cache.take().unwrap_or_default();
        let elem = self.demo.view();
        let mut ui = UserInterface::build(
            elem,
            viewport.logical_size(),
            cache,
            &mut self.renderer,
        );
        self.last_interaction = ui.draw(
            &mut self.renderer,
            &Theme::Dark,
            &renderer::Style::default(),
            self.cursor,
        );
        self.cache = Some(ui.into_cache());

        let damage = Rectangle::with_size(viewport.logical_size());
        let bg = to_iced_color(self.demo.canvas_bg());

        self.renderer.draw(
            &mut self.pixmap.as_mut(),
            &mut self.clip_mask,
            &viewport,
            &[damage],
            bg,
            &[] as &[&str],
        );

        // Un-premultiply tiny-skia BGRA into straight RGBA8 for HTML5 2D ImageData.
        self.rgba_buf.clear();
        for px in self.pixmap.data().chunks_exact(4) {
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
            self.rgba_buf.extend_from_slice(&[r, g, b, a]);
        }

        self.dirty = false;
        self.rgba_buf.clone()
    }
}

impl PreviewApp {
    fn viewport(&self) -> Viewport {
        Viewport::with_physical_size(
            Size::new(self.physical_width(), self.physical_height()),
            f64::from(self.dpr),
        )
    }

    fn dispatch_event(&mut self, event: Event) -> String {
        let viewport = self.viewport();
        let cache = self.cache.take().unwrap_or_default();
        let mut messages: Vec<Msg> = Vec::new();
        let mut clipboard = NoopClipboard;

        let mut ui = UserInterface::build(
            self.demo.view(),
            viewport.logical_size(),
            cache,
            &mut self.renderer,
        );
        let (_state, statuses) = ui.update(
            &[event],
            self.cursor,
            &mut self.renderer,
            &mut clipboard,
            &mut messages,
        );
        let mut cache = ui.into_cache();

        let had_messages = !messages.is_empty();
        for msg in messages {
            self.demo.update(msg);
        }

        // Rebuild briefly to query accurate live mouse::Interaction after state updates.
        let mut ui2 = UserInterface::build(
            self.demo.view(),
            viewport.logical_size(),
            cache,
            &mut self.renderer,
        );
        let interaction = ui2.draw(
            &mut self.renderer,
            &Theme::Dark,
            &renderer::Style::default(),
            self.cursor,
        );
        cache = ui2.into_cache();
        self.cache = Some(cache);

        let captured = statuses
            .iter()
            .any(|s| matches!(s, iced::event::Status::Captured));
        if had_messages || captured || interaction != self.last_interaction || self.cursor != Cursor::Unavailable {
            self.dirty = true;
        }
        // Always mark dirty on pointer move / leave so hover transitions repaint immediately.
        self.dirty = true;
        self.last_interaction = interaction;
        interaction_to_css(interaction).to_owned()
    }
}
