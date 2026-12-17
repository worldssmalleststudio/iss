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

/// Hard upper bound on a single backing-surface edge (8192 px) to prevent OOM / u32 wrap.
const MAX_SURFACE_DIM: u32 = 8192;
/// Hard upper bound on RGBA8 backing-surface allocation (128 MiB).
const MAX_SURFACE_BYTES: usize = 128 * 1024 * 1024;

#[inline]
fn sanitize_dpr(dpr: f32) -> f32 {
    if dpr.is_finite() {
        dpr.clamp(0.25, 3.0)
    } else {
        1.0
    }
}

#[inline]
fn checked_rgba_len(pw: u32, ph: u32) -> Option<usize> {
    if pw == 0 || ph == 0 || pw > MAX_SURFACE_DIM || ph > MAX_SURFACE_DIM {
        return None;
    }
    let pixels = pw.checked_mul(ph)?;
    let bytes_u32 = pixels.checked_mul(4)?;
    let bytes = usize::try_from(bytes_u32).ok()?;
    (bytes <= MAX_SURFACE_BYTES).then_some(bytes)
}

fn compute_physical_dims(
    logical_width: u32,
    logical_height: u32,
    eff_dpr: f32,
) -> Option<(u32, u32, usize)> {
    let lw = logical_width.max(1);
    let lh = logical_height.max(1);
    let pw_f = f64::from(lw) * f64::from(eff_dpr);
    let ph_f = f64::from(lh) * f64::from(eff_dpr);
    if !pw_f.is_finite()
        || !ph_f.is_finite()
        || pw_f > f64::from(u32::MAX)
        || ph_f > f64::from(u32::MAX)
    {
        return None;
    }
    let pw = (pw_f.round() as u32).max(1);
    let ph = (ph_f.round() as u32).max(1);
    let byte_len = checked_rgba_len(pw, ph)?;
    Some((pw, ph, byte_len))
}

#[derive(Clone, Copy, Debug)]
enum PendingCursorEvent {
    Moved(Point),
    Left,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameBreakdown {
    pub total_us: u64,
    pub view_diff_us: u64,
    pub layout_us: u64,
    pub update_us: u64,
    pub widget_draw_us: u64,
    pub damage_us: u64,
    pub rasterize_us: u64,
    pub unpremul_us: u64,
    pub dirty_pixels: u64,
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
    widget_needs_redraw: bool,
    reduced_motion: bool,
    pending_cursor: Option<PendingCursorEvent>,
    virtual_now: iced::time::Instant,
    last_hit_hash: u64,
    last_interaction: Interaction,
    #[cfg(test)]
    view_build_count: usize,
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
        Self::new_native(demo_id, logical_width, logical_height, dpr)
            .map_err(|msg| JsValue::from_str(&msg))
    }

    /// Switches the active demo on this canvas (e.g. Hero tab switch).
    pub fn set_demo(&mut self, demo_id: &str) -> Result<(), JsValue> {
        let mut demo = DemoState::from_id(demo_id)
            .ok_or_else(|| JsValue::from_str(&format!("unknown ISS preview demo: {demo_id}")))?;
        demo.set_reduced_motion(self.reduced_motion);
        self.demo = demo;
        self.renderer.reset(Rectangle::INFINITE);
        self.tree = None;
        self.prev_layers.clear();
        self.prev_paragraphs.clear();
        self.dirty = true;
        self.force_repaint = true;
        self.widget_needs_redraw = false;
        self.pending_cursor = None;
        self.last_hit_hash = u64::MAX;
        self.last_interaction = Interaction::None;
        Ok(())
    }

    /// Resizes the logical viewport and physical backing buffer from integer logical dimensions.
    pub fn resize(&mut self, logical_width: u32, logical_height: u32, dpr: f32) {
        let eff_dpr = sanitize_dpr(dpr);
        let Some((pw, ph, _)) = compute_physical_dims(logical_width, logical_height, eff_dpr)
        else {
            return;
        };
        self.resize_physical(pw, ph, eff_dpr);
    }

    /// Resizes directly to exact 1:1 physical display pixels `(phys_width, phys_height)` at
    /// `dpr` (supporting fractional HiDPI such as `1.25` / `1.5` with zero CSS resampling).
    pub fn resize_physical(&mut self, phys_width: u32, phys_height: u32, dpr: f32) {
        let pw = phys_width.max(1);
        let ph = phys_height.max(1);
        let eff_dpr = sanitize_dpr(dpr);
        if pw == self.phys_width
            && ph == self.phys_height
            && (eff_dpr - self.dpr).abs() < 0.001
        {
            return;
        }
        let Some(byte_len) = checked_rgba_len(pw, ph) else {
            return;
        };
        if !self.try_reallocate_buffers(pw, ph, byte_len) {
            return;
        }
        self.phys_width = pw;
        self.phys_height = ph;
        self.dpr = eff_dpr;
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
        self.dirty || self.force_repaint || self.pending_cursor.is_some()
    }

    /// Forwards the host `prefers-reduced-motion: reduce` setting to active demos.
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        if self.reduced_motion != reduced {
            self.reduced_motion = reduced;
            self.demo.set_reduced_motion(reduced);
            self.dirty = true;
            self.force_repaint = true;
        }
    }

    /// Returns `true` while any CSS transition/animation, Rust spring, or scheduled timer is active.
    pub fn needs_tick(&self) -> bool {
        self.widget_needs_redraw || self.demo.needs_tick()
    }

    /// Returns `true` while 60fps active motion (CSS transitions, springs, 3D tilt, EQ) is running.
    pub fn needs_animation(&self) -> bool {
        self.widget_needs_redraw || self.demo.has_active_motion()
    }

    /// Alias of [`Self::needs_animation`] for clarity at JS bridge call sites.
    pub fn has_active_motion(&self) -> bool {
        self.needs_animation()
    }

    /// Suggested delay before the next tick in milliseconds:
    /// - `0`: run on the next rAF (60fps+ for springs, 3D tilt, `IssBox` CSS transitions, EQ)
    /// - `> 0` and `< u32::MAX`: low-frequency wakeup (e.g. 1Hz playback clock or 1500ms timer)
    /// - `u32::MAX`: fully idle (cancel rAF and timers -> 0.0% CPU)
    pub fn next_tick_ms(&self) -> u32 {
        if self.widget_needs_redraw || self.demo.has_active_motion() {
            0
        } else {
            self.demo.next_slow_tick_ms().unwrap_or(u32::MAX)
        }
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

    /// Configures the universal `util-preset` stage from a preset spec (see
    /// `demos::util_preset`). Returns `true` when every preset class parses cleanly; otherwise
    /// the first diagnostic is readable via `tw_diagnostic()`.
    pub fn set_preset_spec(&mut self, spec: &str) -> bool {
        let (ok, changed) = self.demo.set_tw_classes(spec);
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
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        let pos = Point::new(x, y);
        self.cursor = Cursor::Available(pos);
        // Coalesce into `render_frame()` so pointer moves never run view() + diff() + layout() twice!
        self.pending_cursor = Some(PendingCursorEvent::Moved(pos));
        self.dirty = true;
    }

    pub fn pointer_down(&mut self, x: f32, y: f32, button: u8) {
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        self.flush_pending_cursor();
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
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        self.flush_pending_cursor();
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
        self.pending_cursor = Some(PendingCursorEvent::Left);
        self.dirty = true;
    }

    pub fn pointer_wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32) {
        if !x.is_finite() || !y.is_finite() || !dx.is_finite() || !dy.is_finite() {
            return;
        }
        self.flush_pending_cursor();
        self.cursor = Cursor::Available(Point::new(x, y));
        self.dispatch_event(
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Pixels { x: dx, y: dy },
            }),
            true,
        );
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

        self.flush_pending_cursor();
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

    /// Advances running Rust springs/timers AND flags repaint for active `IssBox` CSS transitions.
    pub fn tick(&mut self, dt_ms: f32) -> bool {
        if !dt_ms.is_finite() || dt_ms < 0.0 {
            return false;
        }
        // Allow up to 5s per step so low-frequency setTimeout wakeups (e.g. 1500ms button timer)
        // consume their full delay accurately; `Spring1D::step` clamps physics substeps to 50ms.
        let clamped_dt = dt_ms.clamp(0.0, 5000.0);
        let stepped =
            self.virtual_now + iced::time::Duration::from_secs_f64(f64::from(clamped_dt) / 1000.0);
        self.virtual_now = iced::time::Instant::now().max(stepped);
        let demo_changed = self.demo.tick(clamped_dt);
        if demo_changed || self.widget_needs_redraw {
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
        if !self.dirty && !self.force_repaint && self.pending_cursor.is_none() {
            return false;
        }
        let viewport = self.viewport();
        let log_size = viewport.logical_size();
        let vp_rect = Rectangle::with_size(log_size);
        let limits = Limits::new(Size::ZERO, log_size);
        let mut clipboard = NoopClipboard;

        #[cfg(test)]
        {
            self.view_build_count += 1;
        }
        let mut elem = self.demo.view();
        let mut tree = match self.tree.take() {
            Some(mut t) => {
                t.diff(&elem);
                t
            }
            None => Tree::new(&elem),
        };
        let mut node = elem.as_widget_mut().layout(&mut tree, &self.renderer, &limits);

        // Coalesced pointer move / leave dispatch inside this single view+diff+layout pass.
        let mut move_mutated = false;
        let mut move_requested_redraw = false;
        if let Some(pending) = self.pending_cursor.take() {
            let ev = match pending {
                PendingCursorEvent::Moved(position) => {
                    Event::Mouse(mouse::Event::CursorMoved { position })
                }
                PendingCursorEvent::Left => Event::Mouse(mouse::Event::CursorLeft),
            };
            let mut move_msgs = Vec::new();
            let (req_redraw, layout_inv) = {
                let mut move_shell = Shell::new(&mut move_msgs);
                elem.as_widget_mut().update(
                    &mut tree,
                    &ev,
                    Layout::new(&node),
                    self.cursor,
                    &self.renderer,
                    &mut clipboard,
                    &mut move_shell,
                    &vp_rect,
                );
                (
                    !matches!(
                        move_shell.redraw_request(),
                        iced::window::RedrawRequest::Wait
                    ),
                    move_shell.is_layout_invalid(),
                )
            };
            if req_redraw {
                self.widget_needs_redraw = true;
                move_requested_redraw = true;
            }
            if !move_msgs.is_empty() {
                move_mutated = true;
                drop(elem);
                for msg in move_msgs {
                    self.demo.update(msg);
                }
                #[cfg(test)]
                {
                    self.view_build_count += 1;
                }
                elem = self.demo.view();
                tree.diff(&elem);
                node = elem.as_widget_mut().layout(&mut tree, &self.renderer, &limits);
            } else if layout_inv {
                move_requested_redraw = true;
                node = elem.as_widget_mut().layout(&mut tree, &self.renderer, &limits);
            }
        }

        let continuous_or_animating = self.force_repaint
            || self.widget_needs_redraw
            || move_mutated
            || move_requested_redraw
            || self.demo.needs_tick();

        let layout = Layout::new(&node);
        if !continuous_or_animating {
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
            if hit_hash == self.last_hit_hash && interaction == prev_interaction {
                self.tree = Some(tree);
                return false;
            }
            self.last_hit_hash = hit_hash;
        } else {
            self.dirty = false;
            self.last_hit_hash = hash_hit_layout(layout, self.cursor);
        }

        // 1. Advance Iced controls + IssBox CSS transitions & animations on monotonic clock.
        self.virtual_now = self.virtual_now.max(iced::time::Instant::now());
        let redraw_now = self.virtual_now;
        let mut redraw_msgs = Vec::new();
        let (redraw_req, redraw_layout_inv) = {
            let mut redraw_shell = Shell::new(&mut redraw_msgs);
            elem.as_widget_mut().update(
                &mut tree,
                &Event::Window(iced::window::Event::RedrawRequested(redraw_now)),
                Layout::new(&node),
                self.cursor,
                &self.renderer,
                &mut clipboard,
                &mut redraw_shell,
                &vp_rect,
            );
            (
                !matches!(
                    redraw_shell.redraw_request(),
                    iced::window::RedrawRequest::Wait
                ),
                redraw_shell.is_layout_invalid(),
            )
        };

        // 2. Record whether any IssBox CSS transition/animation still needs another frame.
        //    Drops cleanly back to `false` (RedrawRequest::Wait) the instant transitions settle.
        self.widget_needs_redraw = redraw_req;

        // 3. Forward messages emitted during RedrawRequested and honor layout invalidations.
        if !redraw_msgs.is_empty() {
            drop(elem);
            for msg in redraw_msgs {
                self.demo.update(msg);
            }
            #[cfg(test)]
            {
                self.view_build_count += 1;
            }
            elem = self.demo.view();
            tree.diff(&elem);
            node = elem.as_widget_mut().layout(&mut tree, &self.renderer, &limits);
        } else if redraw_layout_inv {
            node = elem.as_widget_mut().layout(&mut tree, &self.renderer, &limits);
        }
        let layout = Layout::new(&node);

        // 4. Evaluate mouse_interaction AFTER RedrawRequested + re-layout so CSS cursor is fresh.
        self.last_interaction = elem.as_widget().mouse_interaction(
            &tree,
            layout,
            self.cursor,
            &vp_rect,
            &self.renderer,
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
        iss::rasterize_skia_layers_fast(
            &mut self.renderer,
            &mut self.pixmap.as_mut(),
            &mut self.clip_mask,
            &viewport,
            damage_logical,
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
        let eff_dpr = sanitize_dpr(dpr);
        let (pw, ph, byte_len) = compute_physical_dims(logical_width, logical_height, eff_dpr)
            .ok_or_else(|| {
                format!(
                    "surface dimensions out of safe bounds: {logical_width}x{logical_height} @ {eff_dpr}x"
                )
            })?;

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
            rgba_buf: vec![0; byte_len],
            dirty_px: [0, 0, pw, ph],
            dirty: true,
            force_repaint: true,
            widget_needs_redraw: false,
            reduced_motion: false,
            pending_cursor: None,
            virtual_now: iced::time::Instant::now(),
            last_hit_hash: u64::MAX,
            last_interaction: Interaction::None,
            #[cfg(test)]
            view_build_count: 0,
        })
    }

    fn flush_pending_cursor(&mut self) {
        let Some(pending) = self.pending_cursor.take() else {
            return;
        };
        let ev = match pending {
            PendingCursorEvent::Moved(position) => {
                Event::Mouse(mouse::Event::CursorMoved { position })
            }
            PendingCursorEvent::Left => Event::Mouse(mouse::Event::CursorLeft),
        };
        self.dispatch_event(ev, false);
    }

    /// Returns the rendered straight-RGBA8 pixel buffer (`physical_width * physical_height * 4`).
    pub fn rgba_pixels(&self) -> &[u8] {
        &self.rgba_buf
    }

    /// Native-only microsecond stage breakdown for `render_frame()`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_frame_profiled(&mut self) -> (bool, FrameBreakdown) {
        use std::time::Instant;
        let mut fb = FrameBreakdown::default();
        if !self.dirty && !self.force_repaint && self.pending_cursor.is_none() {
            return (false, fb);
        }
        let t_total = Instant::now();
        let viewport = self.viewport();
        let log_size = viewport.logical_size();
        let vp_rect = Rectangle::with_size(log_size);
        let limits = Limits::new(Size::ZERO, log_size);
        let mut clipboard = NoopClipboard;

        let t0 = Instant::now();
        let mut elem = self.demo.view();
        let mut tree = match self.tree.take() {
            Some(mut t) => {
                t.diff(&elem);
                t
            }
            None => Tree::new(&elem),
        };
        fb.view_diff_us += t0.elapsed().as_micros() as u64;

        let t1 = Instant::now();
        let mut node = elem.as_widget_mut().layout(&mut tree, &self.renderer, &limits);
        fb.layout_us += t1.elapsed().as_micros() as u64;

        let mut move_mutated = false;
        let mut move_requested_redraw = false;
        if let Some(pending) = self.pending_cursor.take() {
            let tu = Instant::now();
            let ev = match pending {
                PendingCursorEvent::Moved(position) => {
                    Event::Mouse(mouse::Event::CursorMoved { position })
                }
                PendingCursorEvent::Left => Event::Mouse(mouse::Event::CursorLeft),
            };
            let mut move_msgs = Vec::new();
            let (req_redraw, layout_inv) = {
                let mut move_shell = Shell::new(&mut move_msgs);
                elem.as_widget_mut().update(
                    &mut tree,
                    &ev,
                    Layout::new(&node),
                    self.cursor,
                    &self.renderer,
                    &mut clipboard,
                    &mut move_shell,
                    &vp_rect,
                );
                (
                    !matches!(
                        move_shell.redraw_request(),
                        iced::window::RedrawRequest::Wait
                    ),
                    move_shell.is_layout_invalid(),
                )
            };
            fb.update_us += tu.elapsed().as_micros() as u64;
            if req_redraw {
                self.widget_needs_redraw = true;
                move_requested_redraw = true;
            }
            if !move_msgs.is_empty() {
                move_mutated = true;
                drop(elem);
                for msg in move_msgs {
                    self.demo.update(msg);
                }
                let tv = Instant::now();
                elem = self.demo.view();
                tree.diff(&elem);
                fb.view_diff_us += tv.elapsed().as_micros() as u64;
                let tl = Instant::now();
                node = elem.as_widget_mut().layout(&mut tree, &self.renderer, &limits);
                fb.layout_us += tl.elapsed().as_micros() as u64;
            } else if layout_inv {
                move_requested_redraw = true;
                let tl = Instant::now();
                node = elem.as_widget_mut().layout(&mut tree, &self.renderer, &limits);
                fb.layout_us += tl.elapsed().as_micros() as u64;
            }
        }

        let continuous_or_animating = self.force_repaint
            || self.widget_needs_redraw
            || move_mutated
            || move_requested_redraw
            || self.demo.needs_tick();

        let layout = Layout::new(&node);
        if !continuous_or_animating {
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
            if hit_hash == self.last_hit_hash && interaction == prev_interaction {
                self.tree = Some(tree);
                fb.total_us = t_total.elapsed().as_micros() as u64;
                return (false, fb);
            }
            self.last_hit_hash = hit_hash;
        } else {
            self.dirty = false;
            self.last_hit_hash = hash_hit_layout(layout, self.cursor);
        }

        let tu2 = Instant::now();
        self.virtual_now = self.virtual_now.max(iced::time::Instant::now());
        let redraw_now = self.virtual_now;
        let mut redraw_msgs = Vec::new();
        let (redraw_req, redraw_layout_inv) = {
            let mut redraw_shell = Shell::new(&mut redraw_msgs);
            elem.as_widget_mut().update(
                &mut tree,
                &Event::Window(iced::window::Event::RedrawRequested(redraw_now)),
                Layout::new(&node),
                self.cursor,
                &self.renderer,
                &mut clipboard,
                &mut redraw_shell,
                &vp_rect,
            );
            (
                !matches!(
                    redraw_shell.redraw_request(),
                    iced::window::RedrawRequest::Wait
                ),
                redraw_shell.is_layout_invalid(),
            )
        };
        fb.update_us += tu2.elapsed().as_micros() as u64;
        self.widget_needs_redraw = redraw_req;

        if !redraw_msgs.is_empty() {
            drop(elem);
            for msg in redraw_msgs {
                self.demo.update(msg);
            }
            let tv = Instant::now();
            elem = self.demo.view();
            tree.diff(&elem);
            fb.view_diff_us += tv.elapsed().as_micros() as u64;
            let tl = Instant::now();
            node = elem.as_widget_mut().layout(&mut tree, &self.renderer, &limits);
            fb.layout_us += tl.elapsed().as_micros() as u64;
        } else if redraw_layout_inv {
            let tl = Instant::now();
            node = elem.as_widget_mut().layout(&mut tree, &self.renderer, &limits);
            fb.layout_us += tl.elapsed().as_micros() as u64;
        }
        let layout = Layout::new(&node);
        self.last_interaction = elem.as_widget().mouse_interaction(
            &tree,
            layout,
            self.cursor,
            &vp_rect,
            &self.renderer,
        );

        self.renderer.reset(vp_rect);
        let dpr = self.dpr;
        let iced_theme = if self.demo.is_dark() {
            Theme::Dark
        } else {
            Theme::Light
        };
        let td = Instant::now();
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
        fb.widget_draw_us = td.elapsed().as_micros() as u64;
        self.tree = Some(tree);

        let pw = self.pixmap.width();
        let ph = self.pixmap.height();
        let tdmg = Instant::now();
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
                fb.damage_us = tdmg.elapsed().as_micros() as u64;
                fb.total_us = t_total.elapsed().as_micros() as u64;
                return (false, fb);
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
                fb.damage_us = tdmg.elapsed().as_micros() as u64;
                fb.total_us = t_total.elapsed().as_micros() as u64;
                return (false, fb);
            }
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
                fb.damage_us = tdmg.elapsed().as_micros() as u64;
                fb.total_us = t_total.elapsed().as_micros() as u64;
                return (false, fb);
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
        fb.damage_us = tdmg.elapsed().as_micros() as u64;
        fb.dirty_pixels = u64::from(px_x1 - px_x0) * u64::from(px_y1 - px_y0);
        self.force_repaint = false;
        self.dirty_px = [px_x0, px_y0, px_x1 - px_x0, px_y1 - px_y0];

        let trast = Instant::now();
        let bg = to_iced_color(self.demo.canvas_bg());
        if full_clear {
            self.pixmap.fill(tiny_skia::Color::TRANSPARENT);
        }
        iss::rasterize_skia_layers_fast(
            &mut self.renderer,
            &mut self.pixmap.as_mut(),
            &mut self.clip_mask,
            &viewport,
            damage_logical,
            bg,
        );
        iss::end_text_frame();
        fb.rasterize_us = trast.elapsed().as_micros() as u64;

        let tun = Instant::now();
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
        fb.unpremul_us = tun.elapsed().as_micros() as u64;
        fb.total_us = t_total.elapsed().as_micros() as u64;
        (true, fb)
    }

    fn collect_paragraphs(
        layers: &[iced_tiny_skia::Layer],
    ) -> Vec<iced_graphics::text::Paragraph> {
        let mut out = Vec::new();
        for l in layers {
            for item in &l.text {
                for t in item.as_slice() {
                    if let iced_graphics::text::Text::Paragraph { paragraph, .. } = t
                        && let Some(p) = paragraph.upgrade() {
                            out.push(p);
                        }
                }
            }
        }
        out
    }

    fn try_reallocate_buffers(&mut self, pw: u32, ph: u32, byte_len: usize) -> bool {
        if let (Some(pm), Some(cm)) = (tiny_skia::Pixmap::new(pw, ph), tiny_skia::Mask::new(pw, ph))
        {
            self.pixmap = pm;
            self.clip_mask = cm;
            self.rgba_buf.resize(byte_len, 0);
            self.dirty_px = [0, 0, pw, ph];
            true
        } else {
            false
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

        #[cfg(test)]
        {
            self.view_build_count += 1;
        }
        let mut elem = self.demo.view();
        let mut tree = match self.tree.take() {
            Some(mut t) => {
                t.diff(&elem);
                t
            }
            None => Tree::new(&elem),
        };
        let node = elem.as_widget_mut().layout(&mut tree, &self.renderer, &limits);
        let (captured, requested_redraw, layout_invalid) = {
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
            (
                shell.is_event_captured(),
                !matches!(shell.redraw_request(), iced::window::RedrawRequest::Wait),
                shell.is_layout_invalid(),
            )
        };
        self.tree = Some(tree);
        drop(elem);

        if requested_redraw {
            self.widget_needs_redraw = true;
        }
        let had_messages = !messages.is_empty();
        for msg in messages {
            self.demo.update(msg);
        }

        self.dirty = true;
        if had_messages || requested_redraw || layout_invalid || (force_if_captured && captured) {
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
    fn preview_app_nan_and_overflow_guards() {
        // NaN DPR falls back safely to 1.0 without poisoning logical dimensions or viewport.
        let mut app =
            PreviewApp::new_native("vault-card", 400, 300, f32::NAN).expect("NaN dpr fallback");
        assert_eq!(app.physical_width(), 400);
        assert_eq!(app.physical_height(), 300);
        assert!(app.logical_width().is_finite() && (app.logical_width() - 400.0).abs() < 0.01);
        assert!(app.logical_height().is_finite() && (app.logical_height() - 300.0).abs() < 0.01);
        assert!(app.render_frame());

        // Huge dimensions that would overflow u32 `pw * ph * 4` return Err cleanly without panic.
        assert!(
            PreviewApp::new_native("vault-card", 40_000, 40_000, 1.0).is_err(),
            "u32 overflow dimensions must return Err"
        );
        assert!(
            PreviewApp::new_native("vault-card", u32::MAX, u32::MAX, 2.0).is_err(),
            "u32::MAX dimensions must return Err"
        );

        // Resize with NaN/Inf DPR clamps cleanly; resize with overflowing dims is ignored safely.
        app.resize(320, 240, f32::NAN);
        assert_eq!(app.physical_width(), 320);
        assert_eq!(app.physical_height(), 240);
        assert!(app.logical_width().is_finite());

        app.resize(40_000, 40_000, 1.0);
        assert_eq!(app.physical_width(), 320, "overflow resize must keep prior valid size");
        assert_eq!(app.physical_height(), 240);
        app.resize_physical(50_000, 50_000, f32::INFINITY);
        assert_eq!(app.physical_width(), 320);
        assert_eq!(app.physical_height(), 240);

        // Non-finite pointer & tick inputs are safely ignored.
        app.pointer_move(f32::NAN, f32::INFINITY);
        assert!(!app.tick(f32::NAN));
        assert!(!app.tick(-10.0));
    }

    #[test]
    fn pointer_move_coalesces_to_single_view_layout_pass() {
        let mut app = PreviewApp::new_native("landing-kibby-review", 480, 320, 1.0)
            .expect("init landing-kibby-review");
        assert!(app.render_frame());
        assert!(!app.needs_tick(), "idle Kibby card must sleep at 0% CPU");
        assert_eq!(app.next_tick_ms(), u32::MAX);

        app.view_build_count = 0;
        // Multiple rapid pointer moves over empty corner coalesce into a single view+layout pass.
        app.pointer_move(8.0, 8.0);
        app.pointer_move(10.0, 10.0);
        app.pointer_move(12.0, 12.0);
        assert_eq!(
            app.view_build_count, 0,
            "pointer_move must defer view+diff+layout to render_frame"
        );
        let _ = app.render_frame();
        assert_eq!(
            app.view_build_count, 1,
            "coalesced pointer_move + render_frame must execute view()+diff()+layout() once"
        );
    }

    #[test]
    fn landing_backdrops_all_5_decode_non_empty_rgba() {
        use crate::demos::landing::{backdrop_handle, LandingLook};
        for look_idx in 0..5 {
            let look = LandingLook::from_index(look_idx);
            assert!(
                backdrop_handle(look).is_some(),
                "embedded WebP backdrop for look {look_idx} must decode cleanly"
            );
        }
    }

    #[test]
    fn landing_soft_static_toggles_and_class_override_change_pixels() {
        let mut app = PreviewApp::new_native("landing-soft-static", 480, 320, 1.0)
            .expect("init landing-soft-static");
        assert!(app.render_frame());
        let base = app.rgba_buf.clone();

        // Playing initially -> EQ animation active at 60fps
        assert!(app.needs_animation());
        assert_eq!(app.next_tick_ms(), 0);

        // Toggle backdrop-blur-xl and scale-105 off via bitmask -> starts 240ms CSS transition
        app.set_params(HERO_TOK_ALL & !HERO_TOK_BLUR & !HERO_TOK_SCALE, 0);
        let _ = app.render_frame();
        assert!(
            app.needs_animation(),
            "toggling blur & scale must activate IssBox CSS transition"
        );
        assert!(app.tick(150.0));
        assert!(app.render_frame());
        assert_ne!(app.rgba_buf, base, "toggling blur & scale must morph pixels");

        // Advance past transition duration to settle
        let _ = app.tick(200.0);
        let _ = app.render_frame();

        // Toggle rounded-3xl off
        let step1 = app.rgba_buf.clone();
        app.set_params(HERO_TOK_ALL & !HERO_TOK_RADIUS, 0);
        let _ = app.render_frame();
        assert!(app.tick(260.0));
        assert!(app.render_frame());
        assert_ne!(app.rgba_buf, step1, "toggling radius must morph pixels");

        // Live tw!() class override with valid classes and typo diagnostic
        assert!(app.set_tw_classes(
            "w-full p-6 rounded-none bg-(--color-card)/90 shadow-none text-(--color-ink)"
        ));
        assert!(app.tw_diagnostic().is_empty());
        let _ = app.render_frame();
        let _ = app.tick(260.0);
        let _ = app.render_frame();

        assert!(!app.set_tw_classes("w-full roundd-xl"));
        assert!(
            app.tw_diagnostic().contains("rounded-xl"),
            "expected typo suggestion in diagnostic, got: {}",
            app.tw_diagnostic()
        );

        // Hover seekbar & click to seek, then click play/pause to settle to 0% idle CPU
        app.set_tw_classes("");
        app.set_params(HERO_TOK_ALL, 0);
        let _ = app.render_frame();
        let _ = app.tick(300.0);
        let _ = app.render_frame();

        // Seekbar sits horizontally centered inside card around y ~= 168
        let mut saw_seek_cursor = false;
        for y in (148..=188).step_by(4) {
            app.pointer_move(240.0, y as f32);
            let _ = app.render_frame();
            if app.cursor() == "pointer" {
                saw_seek_cursor = true;
                break;
            }
        }
        assert!(saw_seek_cursor, "Soft Static scrubber/controls must expose pointer cursor");

        // Pause playback via center play/pause button (x=240, y~=210)
        let mut paused = false;
        for y in (190..=240).step_by(5) {
            app.pointer_move(240.0, y as f32);
            app.pointer_down(240.0, y as f32, 0);
            app.pointer_up(240.0, y as f32, 0);
            let _ = app.render_frame();
            if (app.state_mask() & (1 << 8)) == 0 {
                paused = true;
                break;
            }
        }
        assert!(paused, "clicking Play/Pause must pause playback");
        for _ in 0..40 {
            if !app.needs_tick() {
                break;
            }
            app.tick(50.0);
            let _ = app.render_frame();
        }
        assert!(
            !app.needs_tick() && app.next_tick_ms() == u32::MAX,
            "paused Soft Static must settle to 0% idle CPU"
        );
    }

    #[test]
    fn landing_glass_pass_live_blur_tilt_glare_and_ew_resize_scrubber() {
        let mut app = PreviewApp::new_native("landing-glass-pass", 480, 320, 1.0)
            .expect("init landing-glass-pass");
        assert!(app.render_frame());
        assert_eq!(app.state_mask(), 20, "Glass Pass must default to 20px blur");
        let blur_20 = app.rgba_buf.clone();

        app.set_blur_px(0);
        assert_eq!(app.state_mask(), 0);
        assert!(app.render_frame());
        assert_ne!(app.rgba_buf, blur_20, "setting blur to 0px must change pixels");

        let blur_0 = app.rgba_buf.clone();
        app.set_blur_px(12);
        assert_eq!(app.state_mask(), 12);
        assert!(app.render_frame());
        assert_ne!(app.rgba_buf, blur_0, "setting blur to 12px must change pixels");

        // Pointer move over upper stage activates 3D tilt + specular glare springs
        let pre_tilt = app.rgba_buf.clone();
        app.pointer_move(360.0, 90.0);
        let _ = app.render_frame();
        assert!(
            app.needs_animation(),
            "hovering Glass Pass stage must activate 3D tilt + glare springs"
        );
        assert_eq!(app.next_tick_ms(), 0);
        assert!(app.tick(50.0));
        assert!(app.render_frame());
        assert_ne!(app.rgba_buf, pre_tilt, "3D tilt + glare must update pixels");

        // Pointer leave smoothly eases back and settles to 0% idle CPU
        app.pointer_leave();
        let _ = app.render_frame();
        for _ in 0..40 {
            if !app.needs_tick() {
                break;
            }
            app.tick(32.0);
            let _ = app.render_frame();
        }
        assert!(
            !app.needs_tick() && app.next_tick_ms() == u32::MAX,
            "Glass Pass must settle to 0% idle after pointer leave"
        );

        // Hover blur scrubber near bottom (y ~= 295) -> must expose `ew-resize` cursor!
        let mut scrub_y = None;
        for y in (276..=312).step_by(2) {
            app.pointer_move(240.0, y as f32);
            let _ = app.render_frame();
            if app.cursor() == "ew-resize" {
                scrub_y = Some(y as f32);
                break;
            }
        }
        let sy = scrub_y.expect("Glass Pass blur scrubber must expose ew-resize cursor");

        // Drag continuously along the track to pick an intermediate blur radius
        app.pointer_down(120.0, sy, 0);
        let b_low = app.state_mask();
        app.pointer_move(340.0, sy);
        let _ = app.render_frame();
        let b_high = app.state_mask();
        app.pointer_up(340.0, sy, 0);
        assert!(
            b_high > b_low,
            "dragging Glass Pass scrubber must increase blur continuously ({b_low} -> {b_high})"
        );

        // Keyboard ArrowLeft nudges -2px
        app.key_down("ArrowLeft", "", false, false, false, false);
        assert_eq!(app.state_mask(), b_high.saturating_sub(2));
    }

    #[test]
    fn landing_notif_deck_interactive_click_shuffle_and_expand() {
        let mut app = PreviewApp::new_native("landing-notif-deck", 480, 340, 1.0)
            .expect("init landing-notif-deck");
        assert!(app.render_frame());
        assert_eq!(app.state_mask(), 0);
        let initial = app.rgba_buf.clone();

        // Hover "Expand deck" pill at top-right -> pointer cursor
        app.pointer_move(420.0, 28.0);
        let _ = app.render_frame();
        assert_eq!(app.cursor(), "pointer");

        // Click "Expand deck" pill -> activates 320ms spring fan-out!
        app.pointer_down(420.0, 28.0, 0);
        app.pointer_up(420.0, 28.0, 0);
        let _ = app.render_frame();
        assert_ne!(
            app.state_mask() & (1 << 4),
            0,
            "clicking Expand deck must toggle expanded bit"
        );
        assert!(app.needs_animation(), "expanding deck must start spring animation");
        for _ in 0..30 {
            app.tick(24.0);
            let _ = app.render_frame();
        }
        assert_ne!(app.rgba_buf, initial, "expanding deck must change pixels");

        // Rule 1: while expanded, clicking 2nd card (y ~= 160) promotes card 1 and collapses deck!
        let expanded_px = app.rgba_buf.clone();
        app.pointer_move(240.0, 160.0);
        let _ = app.render_frame();
        assert_eq!(app.cursor(), "pointer", "notification card must expose pointer cursor");
        app.pointer_down(240.0, 160.0, 0);
        app.pointer_up(240.0, 160.0, 0);
        let _ = app.render_frame();
        assert_eq!(
            app.state_mask() & (1 << 4),
            0,
            "clicking expanded card must collapse deck"
        );
        assert_eq!(
            app.state_mask() & 0x3,
            1,
            "clicking 2nd expanded card must promote card 1 to front"
        );
        for _ in 0..35 {
            if !app.needs_tick() {
                break;
            }
            app.tick(24.0);
            let _ = app.render_frame();
        }
        assert_ne!(app.rgba_buf, expanded_px, "promoting & collapsing must change pixels");
        assert!(
            !app.needs_tick() && app.next_tick_ms() == u32::MAX,
            "Notif Deck springs must settle to 0% idle CPU"
        );

        // Rule 2: while stacked, clicking front card (card 1, around y ~= 135) cycles it to back -> card 0 or 2
        app.pointer_move(240.0, 135.0);
        app.pointer_down(240.0, 135.0, 0);
        app.pointer_up(240.0, 135.0, 0);
        let _ = app.render_frame();
        assert_ne!(
            app.state_mask() & 0x3,
            1,
            "clicking stacked front card must cycle it to the back"
        );
    }

    #[test]
    fn landing_releases_panel_xray_inspector_and_cursors() {
        let mut app = PreviewApp::new_native("landing-releases-panel", 480, 360, 1.0)
            .expect("init landing-releases-panel");
        assert!(app.render_frame());
        assert_eq!(app.state_mask(), 0);
        let idle_px = app.rgba_buf.clone();

        // Hover title / crate row area (non-button) -> X-ray activates with crosshair cursor!
        app.pointer_move(140.0, 150.0);
        let _ = app.render_frame();
        assert_ne!(
            app.state_mask() >> 4,
            0,
            "hovering Releases panel node must activate X-ray target"
        );
        assert_eq!(
            app.cursor(),
            "crosshair",
            "hovering non-button X-ray node must expose crosshair cursor"
        );
        assert!(app.tick(40.0));
        assert!(app.render_frame());
        assert_ne!(app.rgba_buf, idle_px, "X-ray outline + tooltip must repaint canvas");

        // Find and hover Publish button near bottom-right of card -> pointer cursor + clickable!
        let mut pub_pos = None;
        for y in (260..=320).step_by(4) {
            app.pointer_move(385.0, y as f32);
            let _ = app.render_frame();
            if app.cursor() == "pointer" {
                pub_pos = Some((385.0, y as f32));
                break;
            }
        }
        let (px, py) = pub_pos.expect("Publish button must expose pointer cursor");
        app.pointer_down(px, py, 0);
        app.pointer_up(px, py, 0);
        let _ = app.render_frame();
        assert_eq!(app.state_mask() & 1, 1, "clicking Publish must set published state");

        // Pointer leave clears X-ray and settles to 0% idle CPU
        app.pointer_leave();
        let _ = app.render_frame();
        assert_eq!(app.state_mask() >> 4, 0);
        for _ in 0..30 {
            if !app.needs_tick() {
                break;
            }
            app.tick(32.0);
            let _ = app.render_frame();
        }
        assert!(
            !app.needs_tick() && app.next_tick_ms() == u32::MAX,
            "Releases Panel must settle to 0% idle after pointer leave"
        );
    }

    #[test]
    fn landing_kibby_review_cursors_timers_and_live_tw_override() {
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

        let mut app = PreviewApp::new_native("landing-kibby-review", 480, 320, 1.0)
            .expect("init landing-kibby-review");
        assert!(app.render_frame());
        let base = app.rgba_buf.clone();

        // Locate Review (right) and Later (left of Review) buttons and assert `pointer` cursor (NEVER `text`!)
        let mut review_pos = None;
        let mut later_pos = None;
        for y in (190..=265).step_by(4) {
            app.pointer_move(345.0, y as f32);
            let _ = app.render_frame();
            assert_ne!(app.cursor(), "text", "Review button must NEVER show text I-beam cursor");
            if app.cursor() == "pointer" && review_pos.is_none() {
                review_pos = Some((345.0, y as f32));
            }
            app.pointer_move(275.0, y as f32);
            let _ = app.render_frame();
            assert_ne!(app.cursor(), "text", "Later button must NEVER show text I-beam cursor");
            if app.cursor() == "pointer" && later_pos.is_none() {
                later_pos = Some((275.0, y as f32));
            }
        }
        let (rx, ry) = review_pos.expect("Review button must expose pointer cursor");
        let (lx, ly) = later_pos.expect("Later button must expose pointer cursor");

        // Click Review -> Reviewed state for 1500ms, then auto-reverts to 0% idle!
        app.pointer_move(rx, ry);
        app.pointer_down(rx, ry, 0);
        app.pointer_up(rx, ry, 0);
        let _ = app.render_frame();
        assert_ne!(app.state_mask() & (1 << 4), 0, "Review click must set reviewed bit");
        assert!(app.needs_tick(), "1500ms Reviewed timer must request scheduled wakeup");

        // Advance past CSS button transition + 1500ms timer
        app.tick(250.0);
        let _ = app.render_frame();
        app.tick(1300.0);
        let _ = app.render_frame();
        assert_eq!(app.state_mask() & (1 << 4), 0, "Reviewed state must auto-revert after 1500ms");

        // Click Later -> Snoozed state for 1500ms, then auto-reverts to 0% idle!
        app.pointer_move(lx, ly);
        app.pointer_down(lx, ly, 0);
        app.pointer_up(lx, ly, 0);
        let _ = app.render_frame();
        assert_ne!(app.state_mask() & (1 << 5), 0, "Later click must set snoozed bit");
        assert!(app.needs_tick(), "1500ms Snoozed timer must request scheduled wakeup");
        app.tick(1550.0);
        let _ = app.render_frame();
        assert_eq!(app.state_mask() & (1 << 5), 0, "Snoozed state must auto-revert after 1500ms");

        // Live tw!() class override + typo diagnostic
        assert!(app.set_tw_classes(
            "w-[340px] p-10 rounded-none bg-(--color-card)/90 text-(--color-ink) shadow-none"
        ));
        assert!(app.tw_diagnostic().is_empty());
        let _ = app.render_frame();
        let _ = app.tick(260.0);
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
            ("util-border-radius", 680, 252),
            ("util-opacity", 680, 244),
            ("util-backdrop-blur", 680, 252),
            ("util-rotate", 680, 252),
            ("util-scale", 680, 252),
            ("util-cursor", 680, 236),
            ("util-touch-action", 680, 260),
            ("util-pointer-events", 680, 256),
            ("util-user-select", 680, 260),
            ("util-resize", 680, 264),
            ("util-scroll-snap-type", 680, 264),
            ("util-transition-property", 680, 256),
            ("util-animation", 680, 256),
            ("util-accent-color", 680, 256),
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

    #[test]
    fn docs_utility_preset_pills_switch_state_and_pixels_across_looks() {
        for (demo_id, w, h, expected_default) in [
            ("util-rotate", 680, 252, 2_u32),
            ("util-border-radius", 680, 252, 2_u32),
            ("util-scale", 680, 252, 2_u32),
            ("util-opacity", 680, 244, 2_u32),
            ("util-background-color", 680, 244, 0_u32),
            ("util-box-shadow", 680, 248, 2_u32),
        ] {
            let mut app = PreviewApp::new_native(demo_id, w, h, 1.0).expect("init util demo");
            assert!(app.render_frame());
            assert_eq!(app.state_mask(), expected_default, "{demo_id} default preset");
            let initial_px = app.rgba_pixels().to_vec();

            // Scan across the bottom preset pill row to click a non-default pill.
            let pill_y = (h - 24) as f32;
            let mut switched = false;
            for x in (140..=540).step_by(24) {
                app.pointer_move(x as f32, pill_y);
                let _ = app.render_frame();
                if app.cursor() == "pointer" {
                    app.pointer_down(x as f32, pill_y, 0);
                    app.pointer_up(x as f32, pill_y, 0);
                    let _ = app.render_frame();
                    if app.state_mask() != expected_default {
                        assert_ne!(
                            app.rgba_pixels(),
                            initial_px.as_slice(),
                            "{demo_id}: clicking a preset pill must repaint pixels"
                        );
                        switched = true;
                        break;
                    }
                }
            }
            assert!(switched, "{demo_id}: clicking bottom preset pills must switch state");

            // Render across all 5 looks without panic after switching preset.
            for look in 0..5 {
                app.set_look(look);
                let _ = app.render_frame();
            }
        }
    }

    #[test]
    fn docs_interactive_wasm_utilities_drag_click_snap_transition_animate_and_accent() {
        // 1. util-touch-action: drag all 3 gesture arenas (2D free pan, clamped X spring, locked vector)
        let mut ta = PreviewApp::new_native("util-touch-action", 680, 260, 1.0)
            .expect("init util-touch-action");
        assert!(ta.render_frame());
        let ta_init = ta.state_mask();
        // Drag left surface (touch-auto) diagonally
        ta.pointer_move(140.0, 110.0);
        let _ = ta.render_frame();
        assert_eq!(ta.cursor(), "grab");
        ta.pointer_down(140.0, 110.0, 0);
        ta.pointer_move(176.0, 124.0);
        let _ = ta.render_frame();
        assert_eq!(ta.cursor(), "grabbing");
        ta.pointer_up(176.0, 124.0, 0);
        let _ = ta.render_frame();
        assert_ne!(ta.state_mask(), ta_init, "touch-auto drag must update offset");

        // Drag middle surface (touch-pan-x) horizontally -> releases into spring return
        ta.pointer_move(340.0, 110.0);
        let _ = ta.render_frame();
        ta.pointer_down(340.0, 110.0, 0);
        ta.pointer_move(382.0, 130.0);
        let _ = ta.render_frame();
        let pan_drag_mask = ta.state_mask();
        assert_ne!((pan_drag_mask >> 12) & 0xff, 128, "touch-pan-x drag must offset X");
        ta.pointer_up(382.0, 130.0, 0);
        let _ = ta.render_frame();
        assert!(ta.needs_animation(), "touch-pan-x release must start spring return");
        for _ in 0..40 {
            if !ta.needs_tick() {
                break;
            }
            ta.tick(24.0);
            let _ = ta.render_frame();
        }
        assert_eq!((ta.state_mask() >> 12) & 0xff, 128, "touch-pan-x must spring back to 0px");

        // Drag right surface (touch-none) to steer custom gesture vector
        let pre_vec = (ta.state_mask() >> 20) & 0xff;
        ta.pointer_move(540.0, 110.0);
        let _ = ta.render_frame();
        assert_eq!(ta.cursor(), "crosshair");
        ta.pointer_down(510.0, 120.0, 0);
        ta.pointer_move(500.0, 95.0);
        let _ = ta.render_frame();
        ta.pointer_up(500.0, 95.0, 0);
        for _ in 0..30 {
            if !ta.needs_tick() {
                break;
            }
            ta.tick(24.0);
            let _ = ta.render_frame();
        }
        assert_ne!((ta.state_mask() >> 20) & 0xff, pre_vec, "touch-none drag must steer vector");
        assert!(!ta.needs_tick(), "touch-action must settle to 0% idle CPU");

        // 2. util-pointer-events: pass-through click on none vs intercepted click on auto
        let mut pe = PreviewApp::new_native("util-pointer-events", 680, 256, 1.0)
            .expect("init util-pointer-events");
        assert!(pe.render_frame());
        assert_eq!(pe.state_mask(), 0);
        // Underlying button sits inside left arena around x=224, y=118
        pe.pointer_move(224.0, 118.0);
        let _ = pe.render_frame();
        assert_eq!(pe.cursor(), "pointer", "pointer-events-none shield must expose button pointer");
        pe.pointer_down(224.0, 118.0, 0);
        pe.pointer_up(224.0, 118.0, 0);
        let _ = pe.render_frame();
        assert_eq!((pe.state_mask() >> 4) & 0xff, 1, "pass-through click must increment button hits");

        // Click second bottom pill (`pointer-events-auto`)
        let pill_y = 232.0;
        let mut switched_auto = false;
        for x in (340..=520).step_by(20) {
            pe.pointer_move(x as f32, pill_y);
            let _ = pe.render_frame();
            if pe.cursor() == "pointer" {
                pe.pointer_down(x as f32, pill_y, 0);
                pe.pointer_up(x as f32, pill_y, 0);
                let _ = pe.render_frame();
                if (pe.state_mask() & 1) == 1 {
                    switched_auto = true;
                    break;
                }
            }
        }
        assert!(switched_auto, "clicking pointer-events-auto pill must engage shield");
        pe.pointer_move(224.0, 118.0);
        let _ = pe.render_frame();
        assert_eq!(pe.cursor(), "not-allowed", "pointer-events-auto shield must expose not-allowed");
        pe.pointer_down(224.0, 118.0, 0);
        pe.pointer_up(224.0, 118.0, 0);
        let _ = pe.render_frame();
        assert_eq!((pe.state_mask() >> 4) & 0xff, 1, "button hits must remain 1 behind shield");
        assert_eq!((pe.state_mask() >> 12) & 0xff, 1, "shield blocked count must increment to 1");

        // 3. util-user-select: drag character range on select-text & single-click select-all
        let mut us = PreviewApp::new_native("util-user-select", 680, 260, 1.0)
            .expect("init util-user-select");
        assert!(us.render_frame());
        let us_init = us.state_mask();
        // Middle row (`select-text`) sits around y=108, x=220..420
        us.pointer_move(240.0, 108.0);
        let _ = us.render_frame();
        assert_eq!(us.cursor(), "text");
        us.pointer_down(220.0, 108.0, 0);
        us.pointer_move(380.0, 108.0);
        let _ = us.render_frame();
        us.pointer_up(380.0, 108.0, 0);
        let _ = us.render_frame();
        assert_ne!(us.state_mask(), us_init, "dragging select-text must update highlighted range");

        // Bottom row (`select-all`) sits around y=156
        us.pointer_move(300.0, 156.0);
        let _ = us.render_frame();
        us.pointer_down(300.0, 156.0, 0);
        us.pointer_up(300.0, 156.0, 0);
        let _ = us.render_frame();
        assert_ne!(us.state_mask() & (1 << 3), 0, "single click on select-all must select full token");

        // 4. util-resize: drag bottom-right corner handle to resize W x H
        let mut rs = PreviewApp::new_native("util-resize", 680, 264, 1.0)
            .expect("init util-resize");
        assert!(rs.render_frame());
        let w0 = (rs.state_mask() >> 4) & 0x3ff;
        let h0 = (rs.state_mask() >> 14) & 0x3ff;
        let mut grip_pos = None;
        'find_grip: for y in (100..=165).step_by(4) {
            for x in (280..=360).step_by(4) {
                rs.pointer_move(x as f32, y as f32);
                let _ = rs.render_frame();
                if rs.cursor() == "nwse-resize" {
                    grip_pos = Some((x as f32, y as f32));
                    break 'find_grip;
                }
            }
        }
        let (gx, gy) = grip_pos.expect("resize corner handle must expose nwse-resize cursor");
        rs.pointer_down(gx, gy, 0);
        rs.pointer_move(gx + 48.0, gy + 18.0);
        let _ = rs.render_frame();
        rs.pointer_up(gx + 48.0, gy + 18.0, 0);
        let _ = rs.render_frame();
        let w1 = (rs.state_mask() >> 4) & 0x3ff;
        let h1 = (rs.state_mask() >> 14) & 0x3ff;
        assert!(w1 > w0 && h1 > h0, "dragging resize handle must grow W and H ({w0}x{h0} -> {w1}x{h1})");

        // 5. util-scroll-snap-type: drag rail, wheel scroll, and switch alignment
        let mut sn = PreviewApp::new_native("util-scroll-snap-type", 680, 264, 1.0)
            .expect("init util-scroll-snap-type");
        assert!(sn.render_frame());
        assert_eq!((sn.state_mask() >> 16) & 0xf, 2, "default snap card must be Card 03 (idx 2)");
        // Drag rail left by 170px to snap to next card
        sn.pointer_move(340.0, 130.0);
        let _ = sn.render_frame();
        assert_eq!(sn.cursor(), "grab");
        sn.pointer_down(400.0, 130.0, 0);
        sn.pointer_move(220.0, 130.0);
        let _ = sn.render_frame();
        sn.pointer_up(220.0, 130.0, 0);
        for _ in 0..40 {
            if !sn.needs_tick() {
                break;
            }
            sn.tick(24.0);
            let _ = sn.render_frame();
        }
        assert_eq!((sn.state_mask() >> 16) & 0xf, 3, "dragging rail left must snap to Card 04 (idx 3)");
        // Wheel scroll back left
        sn.pointer_wheel(340.0, 130.0, -190.0, 0.0);
        for _ in 0..40 {
            if !sn.needs_tick() {
                break;
            }
            sn.tick(24.0);
            let _ = sn.render_frame();
        }
        assert_eq!((sn.state_mask() >> 16) & 0xf, 2, "wheel scrolling left must snap back to Card 03");

        // 6. util-transition-property: real interpolate_styles animation & 0% idle settle
        let mut tr = PreviewApp::new_native("util-transition-property", 680, 256, 1.0)
            .expect("init util-transition-property");
        assert!(tr.render_frame());
        let tr_rest = tr.rgba_pixels().to_vec();
        // Hover over specimen card (around x=210, y=108) -> triggers 300ms transition
        tr.pointer_move(210.0, 108.0);
        let _ = tr.render_frame();
        assert!(tr.needs_animation(), "hovering transition card must start interpolation");
        assert!(tr.tick(150.0));
        assert!(tr.render_frame());
        let tr_mid = tr.rgba_pixels().to_vec();
        assert_ne!(tr_mid, tr_rest, "mid-transition frame must interpolate pixels");
        let _ = tr.tick(200.0);
        let _ = tr.render_frame();
        assert!(!tr.needs_tick(), "settled transition must drop to 0% idle CPU");

        // 7. util-animation: continuous keyframe playback + Pause settles to 0% CPU
        let mut an = PreviewApp::new_native("util-animation", 680, 256, 1.0)
            .expect("init util-animation");
        assert!(an.render_frame());
        assert!(an.needs_animation(), "util-animation must play continuously by default");
        let an_f0 = an.rgba_pixels().to_vec();
        assert!(an.tick(180.0));
        assert!(an.render_frame());
        assert_ne!(an.rgba_pixels(), an_f0.as_slice(), "animate-spin tick must rotate pixels");
        // Click Pause button on right control card (around x=500, y=76)
        let mut paused = false;
        for y in (60..=105).step_by(5) {
            an.pointer_move(500.0, y as f32);
            let _ = an.render_frame();
            if an.cursor() == "pointer" {
                an.pointer_down(500.0, y as f32, 0);
                an.pointer_up(500.0, y as f32, 0);
                let _ = an.render_frame();
                if (an.state_mask() & (1 << 8)) == 0 {
                    paused = true;
                    break;
                }
            }
        }
        assert!(paused, "clicking Pause must pause keyframe animation");
        assert!(!an.needs_tick() && an.next_tick_ms() == u32::MAX);

        // 8. util-accent-color: switch presets + toggle checkbox/radio/slider
        let mut ac = PreviewApp::new_native("util-accent-color", 680, 256, 1.0)
            .expect("init util-accent-color");
        assert!(ac.render_frame());
        let ac_sky = ac.rgba_pixels().to_vec();
        // Switch preset pill to amber / rose / ink
        for x in (260..=560).step_by(30) {
            ac.pointer_move(x as f32, 232.0);
            let _ = ac.render_frame();
            if ac.cursor() == "pointer" {
                ac.pointer_down(x as f32, 232.0, 0);
                ac.pointer_up(x as f32, 232.0, 0);
                let _ = ac.render_frame();
                if (ac.state_mask() & 0x7) != 0 {
                    break;
                }
            }
        }
        assert_ne!(ac.state_mask() & 0x7, 0, "clicking accent preset pill must switch accent");
        assert_ne!(ac.rgba_pixels(), ac_sky.as_slice(), "switching accent preset must re-tint controls");
    }

    #[test]
    fn landing_interactive_transforms_and_filters_never_panic_across_all_5_looks() {
        // (a) landing-kibby-review: hover + pointerdown/render/mid-transition tick/pointerup on
        // Review & Later across all 5 looks (exercises active:scale-[0.96] + hover:brightness-[1.08]
        // and near-identity transition translation fast-path inside backdrop-capturing stack_tw).
        let mut kibby = PreviewApp::new_native("landing-kibby-review", 480, 320, 1.0)
            .expect("init landing-kibby-review");
        assert!(kibby.render_frame());
        let mut review_pos = None;
        let mut later_pos = None;
        for y in (200..=260).step_by(8) {
            if review_pos.is_none() {
                kibby.pointer_move(345.0, y as f32);
                let _ = kibby.render_frame();
                if kibby.cursor() == "pointer" {
                    review_pos = Some((345.0, y as f32));
                }
            }
            if later_pos.is_none() {
                kibby.pointer_move(275.0, y as f32);
                let _ = kibby.render_frame();
                if kibby.cursor() == "pointer" {
                    later_pos = Some((275.0, y as f32));
                }
            }
            if review_pos.is_some() && later_pos.is_some() {
                break;
            }
        }
        let (rx, ry) = review_pos.expect("Review button hit");
        let (lx, ly) = later_pos.expect("Later button hit");

        for look in 0..5 {
            kibby.set_look(look);
            let _ = kibby.render_frame();

            // Click Review and sweep off mid-transition (16ms + 30ms) so brightness/scale overlap.
            kibby.pointer_move(rx, ry);
            let _ = kibby.render_frame();
            kibby.pointer_down(rx, ry, 0);
            let _ = kibby.render_frame();
            kibby.tick(16.0);
            let _ = kibby.render_frame();
            kibby.pointer_up(rx, ry, 0);
            let _ = kibby.render_frame();
            kibby.pointer_move(rx, ry + 40.0);
            let _ = kibby.render_frame();
            kibby.tick(30.0);
            let _ = kibby.render_frame();

            // Click Later and advance past 1500ms timer.
            kibby.pointer_move(lx, ly);
            let _ = kibby.render_frame();
            kibby.pointer_down(lx, ly, 0);
            let _ = kibby.render_frame();
            kibby.tick(16.0);
            let _ = kibby.render_frame();
            kibby.pointer_up(lx, ly, 0);
            let _ = kibby.render_frame();
            kibby.tick(1550.0);
            let _ = kibby.render_frame();
        }

        // (b) landing-glass-pass: pointermove 3D tilt (rotate-x/y) + blur scrubber drag across all 5 looks.
        let mut glass = PreviewApp::new_native("landing-glass-pass", 480, 360, 1.0)
            .expect("init landing-glass-pass");
        assert!(glass.render_frame());
        for look in 0..5 {
            glass.set_look(look);
            let _ = glass.render_frame();
            for &(px, py) in &[(140.0_f32, 95.0_f32), (340.0, 175.0)] {
                glass.pointer_move(px, py);
                let _ = glass.render_frame();
                glass.tick(24.0);
                let _ = glass.render_frame();
            }
            glass.pointer_move(240.0, 290.0);
            let _ = glass.render_frame();
            glass.pointer_down(240.0, 290.0, 0);
            let _ = glass.render_frame();
            for sx in [140.0_f32, 340.0] {
                glass.pointer_move(sx, 290.0);
                let _ = glass.render_frame();
                glass.tick(16.0);
                let _ = glass.render_frame();
            }
            glass.pointer_up(340.0, 290.0, 0);
            let _ = glass.render_frame();
            glass.pointer_leave();
            let _ = glass.render_frame();
            glass.tick(200.0);
            let _ = glass.render_frame();
        }

        // (c) landing-soft-static: scale-105 toggle + look switches + button press across all 5 looks.
        let mut soft = PreviewApp::new_native("landing-soft-static", 480, 340, 1.0)
            .expect("init landing-soft-static");
        assert!(soft.render_frame());
        for look in 0..5 {
            soft.set_look(look);
            let _ = soft.render_frame();
            soft.set_params(0x3f & !(1 << 5), 0);
            let _ = soft.render_frame();
            soft.tick(40.0);
            let _ = soft.render_frame();
            soft.set_params(0x3f, 0);
            let _ = soft.render_frame();
            soft.tick(40.0);
            let _ = soft.render_frame();
            soft.pointer_move(240.0, 232.0);
            let _ = soft.render_frame();
            soft.pointer_down(240.0, 232.0, 0);
            let _ = soft.render_frame();
            soft.pointer_up(240.0, 232.0, 0);
            let _ = soft.render_frame();
        }
    }
}
