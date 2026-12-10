//! Radial Inspector: 120 FPS pure-`wgpu` interactive showcase for ISS v0.3.
//!
//! Run on desktop with:
//! `cargo run --release -p iss --no-default-features --features wgpu --example radial_inspector`

#![forbid(unsafe_code)]

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Instant;

use iced::advanced::graphics::color as gfx_color;
use iced::advanced::graphics::mesh::{self, Indexed, Mesh, SolidVertex2D};
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::text::{self as adv_text, Renderer as _};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::alignment;
use iced::keyboard::{self, key::Named, Key};
use iced::mouse;
use iced::widget::{button, Space};
use iced::{
    Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Size, Theme, Transformation,
    Vector,
};

use iss::{
    box_tw, col_tw, dark_scope, light_scope, row_tw, stack_tw, svg_tw, text_tw, tw, IssColor,
    IssStyle, SvgLineCap, SvgLineJoin, SvgScene, TwExt,
};

const WINDOW_W: f32 = 1120.0;
const WINDOW_H: f32 = 820.0;

const R_INNER: f32 = 216.0;
const HALF_W_INNER: f32 = 27.0;
const R_OUTER: f32 = 282.0;
const HALF_W_OUTER: f32 = 23.0;
const MAX_NAME_CHARS: usize = 22;

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title("Radial Inspector")
        .window_size((WINDOW_W, WINDOW_H))
        .antialiasing(true)
        .theme(App::iced_theme)
        .run()
}

// ============================================================================
// Domain Model & Spring Physics
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlendMode {
    Normal,
    Multiply,
    Screen,
    Difference,
}

impl BlendMode {
    const ALL: [BlendMode; 4] = [
        BlendMode::Normal,
        BlendMode::Multiply,
        BlendMode::Screen,
        BlendMode::Difference,
    ];

    fn index(self) -> usize {
        match self {
            BlendMode::Normal => 0,
            BlendMode::Multiply => 1,
            BlendMode::Screen => 2,
            BlendMode::Difference => 3,
        }
    }

    fn from_index(idx: usize) -> Self {
        match idx {
            0 => BlendMode::Normal,
            1 => BlendMode::Multiply,
            2 => BlendMode::Screen,
            _ => BlendMode::Difference,
        }
    }

    fn label(self) -> &'static str {
        match self {
            BlendMode::Normal => "normal",
            BlendMode::Multiply => "multiply",
            BlendMode::Screen => "screen",
            BlendMode::Difference => "difference",
        }
    }

    fn apply_style(self, style: IssStyle) -> IssStyle {
        match self {
            BlendMode::Normal => style.mix_blend_normal(),
            BlendMode::Multiply => style.mix_blend_multiply(),
            BlendMode::Screen => style.mix_blend_screen(),
            BlendMode::Difference => style.mix_blend_difference(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TintMode {
    None,
    Warm,
    Mono,
}

impl TintMode {
    const ALL: [TintMode; 3] = [TintMode::None, TintMode::Warm, TintMode::Mono];

    fn index(self) -> usize {
        match self {
            TintMode::None => 0,
            TintMode::Warm => 1,
            TintMode::Mono => 2,
        }
    }

    fn from_index(idx: usize) -> Self {
        match idx {
            0 => TintMode::None,
            1 => TintMode::Warm,
            _ => TintMode::Mono,
        }
    }

    fn label(self) -> &'static str {
        match self {
            TintMode::None => "none",
            TintMode::Warm => "warm",
            TintMode::Mono => "mono",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ControlId {
    Opacity = 0,
    Blur = 1,
    Blend = 2,
    Snap = 3,
    Name = 4,
    Effects = 5,
    Shadow = 6,
    Tilt3d = 7,
    Tint = 8,
    Contrast = 9,
}

impl ControlId {
    const COUNT: usize = 10;

    fn idx(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy)]
struct Spring {
    value: f32,
    velocity: f32,
    target: f32,
    stiffness: f32,
    damping: f32,
}

impl Spring {
    fn new(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
            stiffness,
            damping,
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < 0.0008 && self.velocity.abs() < 0.002
    }

    fn step(&mut self, dt: f32) -> bool {
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        let max_sub = 0.004_f32;
        let clamped_dt = dt.clamp(0.0005, 0.033);
        let steps = ((clamped_dt / max_sub).ceil() as usize).max(1);
        let h = clamped_dt / (steps as f32);
        for _ in 0..steps {
            let accel = -self.stiffness * (self.value - self.target) - self.damping * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

// ============================================================================
// Application State & Messages
// ============================================================================

struct App {
    // Theme: Paper (false) / Ink (true)
    ink_mode: bool,

    // Inner ring controls
    opacity: f32, // 0.0..=100.0
    blur: f32,    // 0.0..=20.0
    blend: BlendMode,
    snap: bool,
    layer_name: String,
    editing_name: bool,
    effects_open: bool,

    // Outer ring controls
    shadow: f32,   // 0.0..=100.0
    contrast: f32, // 100.0..=180.0
    tint: TintMode,
    tilt_3d: bool,

    // Springs for silky 120 FPS motion (settling strictly to 0% idle CPU)
    theme_sp: Spring,
    effects_sp: Spring,
    blend_sp: Spring,
    tint_sp: Spring,
    name_expand_sp: Spring,
    tilt_sp: Spring,
    parallax_x_sp: Spring,
    parallax_y_sp: Spring,
    snap_sp: Spring,
    opacity_sp: Spring,
    blur_sp: Spring,
    shadow_sp: Spring,
    contrast_sp: Spring,
    sepia_sp: Spring,
    mono_sp: Spring,
    hover_sp: [Spring; ControlId::COUNT],

    last_tick: Option<Instant>,
}

#[derive(Debug, Clone)]
enum Message {
    Tick(Instant),
    SetInkMode(bool),
    SetOpacity(f32),
    SetBlur(f32),
    SelectBlend(BlendMode),
    ToggleSnap,
    FocusName(bool),
    NamePushChar(char),
    NameBackspace,
    ToggleEffects,
    SetShadow(f32),
    SetContrast(f32),
    SelectTint(TintMode),
    ToggleTilt3d,
    SetHover(Option<ControlId>),
    SetParallax(f32, f32),
}

impl App {
    fn new() -> Self {
        let initial_name = String::from("layer");
        let name_expand = name_expand_target(&initial_name);
        Self {
            ink_mode: false,
            opacity: 84.0,
            blur: 0.0,
            blend: BlendMode::Multiply,
            snap: false,
            layer_name: initial_name,
            editing_name: false,
            effects_open: false,
            shadow: 30.0,
            contrast: 100.0,
            tint: TintMode::None,
            tilt_3d: false,
            theme_sp: Spring::new(0.0, 290.0, 28.0),
            effects_sp: Spring::new(0.0, 320.0, 26.0),
            blend_sp: Spring::new(BlendMode::Multiply.index() as f32, 480.0, 34.0),
            tint_sp: Spring::new(TintMode::None.index() as f32, 480.0, 34.0),
            name_expand_sp: Spring::new(name_expand, 300.0, 26.0),
            tilt_sp: Spring::new(0.0, 250.0, 23.0),
            parallax_x_sp: Spring::new(0.0, 170.0, 20.0),
            parallax_y_sp: Spring::new(0.0, 170.0, 20.0),
            snap_sp: Spring::new(0.0, 420.0, 28.0),
            opacity_sp: Spring::new(84.0, 680.0, 44.0),
            blur_sp: Spring::new(0.0, 680.0, 44.0),
            shadow_sp: Spring::new(30.0, 680.0, 44.0),
            contrast_sp: Spring::new(100.0, 680.0, 44.0),
            sepia_sp: Spring::new(0.0, 360.0, 30.0),
            mono_sp: Spring::new(0.0, 360.0, 30.0),
            hover_sp: [Spring::new(0.0, 460.0, 34.0); ControlId::COUNT],
            last_tick: None,
        }
    }

    fn iced_theme(&self) -> Theme {
        if self.ink_mode {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    fn is_animating(&self) -> bool {
        !self.theme_sp.is_settled()
            || !self.effects_sp.is_settled()
            || !self.blend_sp.is_settled()
            || !self.tint_sp.is_settled()
            || !self.name_expand_sp.is_settled()
            || !self.tilt_sp.is_settled()
            || !self.parallax_x_sp.is_settled()
            || !self.parallax_y_sp.is_settled()
            || !self.snap_sp.is_settled()
            || !self.opacity_sp.is_settled()
            || !self.blur_sp.is_settled()
            || !self.shadow_sp.is_settled()
            || !self.contrast_sp.is_settled()
            || !self.sepia_sp.is_settled()
            || !self.mono_sp.is_settled()
            || self.hover_sp.iter().any(|s| !s.is_settled())
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Tick(now) => {
                let dt = self
                    .last_tick
                    .map(|prev| now.saturating_duration_since(prev).as_secs_f32())
                    .unwrap_or(1.0 / 120.0);
                self.last_tick = Some(now);

                let mut active = false;
                active |= self.theme_sp.step(dt);
                active |= self.effects_sp.step(dt);
                active |= self.blend_sp.step(dt);
                active |= self.tint_sp.step(dt);
                active |= self.name_expand_sp.step(dt);
                active |= self.tilt_sp.step(dt);
                active |= self.parallax_x_sp.step(dt);
                active |= self.parallax_y_sp.step(dt);
                active |= self.snap_sp.step(dt);
                active |= self.opacity_sp.step(dt);
                active |= self.blur_sp.step(dt);
                active |= self.shadow_sp.step(dt);
                active |= self.contrast_sp.step(dt);
                active |= self.sepia_sp.step(dt);
                active |= self.mono_sp.step(dt);
                for sp in &mut self.hover_sp {
                    active |= sp.step(dt);
                }
                if !active {
                    self.last_tick = None;
                }
            }
            Message::SetInkMode(ink) => {
                self.ink_mode = ink;
                self.theme_sp.set_target(if ink { 1.0 } else { 0.0 });
                self.last_tick = None;
            }
            Message::SetOpacity(val) => {
                let v = if self.snap {
                    (val / 10.0).round() * 10.0
                } else {
                    val.round()
                }
                .clamp(0.0, 100.0);
                self.opacity = v;
                self.opacity_sp.set_target(v);
                self.last_tick = None;
            }
            Message::SetBlur(val) => {
                let v = if self.snap {
                    (val / 2.0).round() * 2.0
                } else {
                    (val * 10.0).round() / 10.0
                }
                .clamp(0.0, 20.0);
                self.blur = v;
                self.blur_sp.set_target(v);
                self.last_tick = None;
            }
            Message::SelectBlend(mode) => {
                self.blend = mode;
                self.blend_sp.set_target(mode.index() as f32);
                self.last_tick = None;
            }
            Message::ToggleSnap => {
                self.snap = !self.snap;
                self.snap_sp.set_target(if self.snap { 1.0 } else { 0.0 });
                if self.snap {
                    self.opacity = ((self.opacity / 10.0).round() * 10.0).clamp(0.0, 100.0);
                    self.blur = ((self.blur / 2.0).round() * 2.0).clamp(0.0, 20.0);
                    self.shadow = ((self.shadow / 10.0).round() * 10.0).clamp(0.0, 100.0);
                    self.contrast = ((self.contrast / 10.0).round() * 10.0).clamp(100.0, 180.0);
                    self.opacity_sp.set_target(self.opacity);
                    self.blur_sp.set_target(self.blur);
                    self.shadow_sp.set_target(self.shadow);
                    self.contrast_sp.set_target(self.contrast);
                }
                self.last_tick = None;
            }
            Message::FocusName(focused) => {
                self.editing_name = focused;
            }
            Message::NamePushChar(ch) => {
                if self.layer_name.chars().count() < MAX_NAME_CHARS {
                    self.layer_name.push(ch);
                    self.name_expand_sp
                        .set_target(name_expand_target(&self.layer_name));
                    self.last_tick = None;
                }
            }
            Message::NameBackspace => {
                if self.layer_name.pop().is_some() {
                    self.name_expand_sp
                        .set_target(name_expand_target(&self.layer_name));
                    self.last_tick = None;
                }
            }
            Message::ToggleEffects => {
                self.effects_open = !self.effects_open;
                self.effects_sp
                    .set_target(if self.effects_open { 1.0 } else { 0.0 });
                self.last_tick = None;
            }
            Message::SetShadow(val) => {
                let v = if self.snap {
                    (val / 10.0).round() * 10.0
                } else {
                    val.round()
                }
                .clamp(0.0, 100.0);
                self.shadow = v;
                self.shadow_sp.set_target(v);
                self.last_tick = None;
            }
            Message::SetContrast(val) => {
                let v = if self.snap {
                    (val / 10.0).round() * 10.0
                } else {
                    val.round()
                }
                .clamp(100.0, 180.0);
                self.contrast = v;
                self.contrast_sp.set_target(v);
                self.last_tick = None;
            }
            Message::SelectTint(tint) => {
                self.tint = tint;
                self.tint_sp.set_target(tint.index() as f32);
                self.sepia_sp
                    .set_target(if tint == TintMode::Warm { 76.0 } else { 0.0 });
                self.mono_sp
                    .set_target(if tint == TintMode::Mono { 100.0 } else { 0.0 });
                self.last_tick = None;
            }
            Message::ToggleTilt3d => {
                self.tilt_3d = !self.tilt_3d;
                self.tilt_sp
                    .set_target(if self.tilt_3d { 1.0 } else { 0.0 });
                if !self.tilt_3d {
                    self.parallax_x_sp.set_target(0.0);
                    self.parallax_y_sp.set_target(0.0);
                }
                self.last_tick = None;
            }
            Message::SetHover(hovered) => {
                for (i, sp) in self.hover_sp.iter_mut().enumerate() {
                    let target = if hovered.is_some_and(|id| id.idx() == i) {
                        1.0
                    } else {
                        0.0
                    };
                    if (sp.target - target).abs() > 0.001 {
                        sp.set_target(target);
                        self.last_tick = None;
                    }
                }
            }
            Message::SetParallax(px, py) => {
                let tx = if self.tilt_3d { px } else { 0.0 };
                let ty = if self.tilt_3d { py } else { 0.0 };
                if (self.parallax_x_sp.target - tx).abs() > 0.01
                    || (self.parallax_y_sp.target - ty).abs() > 0.01
                {
                    self.parallax_x_sp.set_target(tx);
                    self.parallax_y_sp.set_target(ty);
                    self.last_tick = None;
                }
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let stage = self.view_center_stage();
        let theme_pill = self.view_theme_pill();

        let snapshot = DialSnapshot {
            theme_t: self.theme_sp.value.clamp(0.0, 1.0),
            effects_t: self.effects_sp.value.clamp(0.0, 1.0),
            effects_open: self.effects_open,
            opacity: self.opacity,
            opacity_vis: self.opacity_sp.value.clamp(0.0, 100.0),
            blur: self.blur,
            blur_vis: self.blur_sp.value.clamp(0.0, 20.0),
            blend_vis: self.blend_sp.value.clamp(0.0, 3.0),
            snap: self.snap,
            snap_t: self.snap_sp.value.clamp(0.0, 1.0),
            layer_name: self.layer_name.clone(),
            editing_name: self.editing_name,
            name_expand_t: self.name_expand_sp.value.clamp(0.0, 1.0),
            shadow: self.shadow,
            shadow_vis: self.shadow_sp.value.clamp(0.0, 100.0),
            contrast: self.contrast,
            contrast_vis: self.contrast_sp.value.clamp(100.0, 180.0),
            tint: self.tint,
            tint_vis: self.tint_sp.value.clamp(0.0, 2.0),
            tilt_3d: self.tilt_3d,
            tilt_t: self.tilt_sp.value.clamp(0.0, 1.0),
            hover: [
                self.hover_sp[0].value.clamp(0.0, 1.0),
                self.hover_sp[1].value.clamp(0.0, 1.0),
                self.hover_sp[2].value.clamp(0.0, 1.0),
                self.hover_sp[3].value.clamp(0.0, 1.0),
                self.hover_sp[4].value.clamp(0.0, 1.0),
                self.hover_sp[5].value.clamp(0.0, 1.0),
                self.hover_sp[6].value.clamp(0.0, 1.0),
                self.hover_sp[7].value.clamp(0.0, 1.0),
                self.hover_sp[8].value.clamp(0.0, 1.0),
                self.hover_sp[9].value.clamp(0.0, 1.0),
            ],
            is_animating: self.is_animating(),
        };

        let workspace: Element<'_, Message> = Element::new(RadialWorkspaceWidget {
            snapshot,
            center_stage: stage,
            theme_pill,
        });

        if self.ink_mode {
            dark_scope(workspace)
        } else {
            light_scope(workspace)
        }
    }

    fn view_center_stage(&self) -> Element<'_, Message> {
        let t = self.theme_sp.value.clamp(0.0, 1.0);
        let pal = Palette::lerp(t);

        // Reference calibration backdrop directly behind the live layer inside `isolate`.
        // Provides crisp archival tone + charcoal band + subtle vermilion meridian so
        // `multiply`, `screen`, and `difference` produce unmistakable live GPU blends.
        let ref_disc_bg = color_to_iss(lerp_color(hex(0xEAE7DF), hex(0x1E2229), t));
        let ref_band_bg = color_to_iss(lerp_color(hex(0x27272B), hex(0xDFDCD3), t));
        let ref_stripe_bg = color_to_iss(pal.accent_dot);
        let ref_ring_border = color_to_iss(lerp_color(hex(0xD8D4CA), hex(0x313640), t));

        let reference_backdrop = box_tw(
            stack_tw(
                [
                    // High-contrast vertical tonal half inside the calibration disc
                    box_tw(
                        Space::new().width(114).height(228),
                        IssStyle::new()
                            .merge(tw!("absolute top-0 right-0 w-[114px] h-[228px]"))
                            .bg(ref_band_bg),
                    ),
                    // Crisp warm vermilion registration accent bar
                    box_tw(
                        Space::new().width(4).height(228),
                        IssStyle::new()
                            .merge(tw!("absolute top-0 left-[112px] w-[4px] h-[228px]"))
                            .bg(ref_stripe_bg),
                    ),
                    // Subtle opposing tonal circle accent for rich blend overlap
                    box_tw(
                        Space::new().width(74).height(74),
                        IssStyle::new()
                            .merge(tw!("absolute bottom-6 left-7 w-[74px] h-[74px] rounded-full"))
                            .bg(color_to_iss(lerp_color(
                                Color::from_rgba8(24, 24, 27, 0.14),
                                Color::from_rgba8(236, 234, 228, 0.14),
                                t,
                            ))),
                    ),
                ],
                tw!("relative w-[228px] h-[228px]"),
            ),
            IssStyle::new()
                .merge(tw!(
                    "w-[228px] h-[228px] rounded-full overflow-hidden border"
                ))
                .bg(ref_disc_bg)
                .border_color(ref_ring_border),
        );

        // Live GPU Layer Card powered by real ISS v0.3 wgpu shaders:
        // opacity, blur, mix-blend-mode, drop-shadow, contrast, sepia/grayscale, 3D tilt.
        let disc_bg = color_to_iss(lerp_color(hex(0xF5F3EE), hex(0x252932), t));
        let disc_border = color_to_iss(lerp_color(hex(0xD3CFC5), hex(0x3E4451), t));
        let emblem_stroke = lerp_color(hex(0x18181B), hex(0xECEAE4), t);
        let emblem_accent = pal.accent_dot;

        let emblem = SvgScene::new(38.0, 38.0)
            .circle(19.0, 19.0, 15.0)
            .circle(19.0, 19.0, 7.5)
            .line(19.0, 1.5, 19.0, 7.0)
            .line(19.0, 31.0, 19.0, 36.5)
            .line(1.5, 19.0, 7.0, 19.0)
            .line(31.0, 19.0, 36.5, 19.0)
            .line_cap(SvgLineCap::Round)
            .line_join(SvgLineJoin::Round);

        let emblem_core = SvgScene::new(14.0, 14.0).circle(7.0, 7.0, 3.8);

        let display_name = if self.layer_name.is_empty() {
            "untitled".to_string()
        } else {
            self.layer_name.clone()
        };

        let title_color = color_to_iss(lerp_color(hex(0x18181B), hex(0xECEAE4), t));
        let sub_color = color_to_iss(lerp_color(hex(0x76746E), hex(0x9095A0), t));

        let layer_disc_content = col_tw(
            [
                stack_tw(
                    [
                        svg_tw(
                            emblem,
                            IssStyle::new()
                                .merge(tw!("w-[38px] h-[38px] fill-none stroke-[1.5]"))
                                .stroke(color_to_iss(emblem_stroke)),
                        ),
                        box_tw(
                            svg_tw(
                                emblem_core,
                                IssStyle::new()
                                    .merge(tw!("w-[14px] h-[14px] stroke-none"))
                                    .fill(color_to_iss(emblem_accent)),
                            ),
                            tw!("w-[38px] h-[38px] items-center justify-center"),
                        ),
                    ],
                    tw!("w-[38px] h-[38px]"),
                ),
                text_tw(
                    display_name,
                    IssStyle::new()
                        .merge(tw!(
                            "text-[13px] font-semibold tracking-tight text-center max-w-[126px] truncate"
                        ))
                        .text_color(title_color),
                )
                .into(),
                text_tw(
                    self.blend.label(),
                    IssStyle::new()
                        .merge(tw!("text-[10px] font-medium tracking-wide text-center"))
                        .text_color(sub_color),
                )
                .into(),
            ],
            tw!("items-center justify-center gap-1.5"),
        );

        let mut layer_style = IssStyle::new()
            .merge(tw!(
                "w-[154px] h-[154px] rounded-full border items-center justify-center"
            ))
            .bg(disc_bg)
            .border_color(disc_border);

        // Live GPU Gaussian blur (0px..20px)
        let blur_px = self.blur_sp.value.clamp(0.0, 20.0);
        if blur_px > 0.05 {
            layer_style = layer_style.blur_px(blur_px);
        }

        // Live GPU contrast (100%..180%)
        let contrast_val = self.contrast_sp.value.clamp(100.0, 180.0);
        if (contrast_val - 100.0).abs() > 0.5 {
            layer_style = layer_style.contrast_factor(contrast_val / 100.0);
        }

        // Live GPU sepia / grayscale tint
        let sepia_pct = self.sepia_sp.value.clamp(0.0, 100.0);
        if sepia_pct > 0.5 {
            layer_style = layer_style.sepia_pct(sepia_pct);
        }
        let mono_pct = self.mono_sp.value.clamp(0.0, 100.0);
        if mono_pct > 0.5 {
            layer_style = layer_style.grayscale_pct(mono_pct);
        }

        // Live GPU drop-shadow (0%..100%)
        let shadow_frac = (self.shadow_sp.value / 100.0).clamp(0.0, 1.0);
        if shadow_frac > 0.008 {
            let dy = 3.0 + 18.0 * shadow_frac;
            let blur_r = 6.0 + 26.0 * shadow_frac;
            let alpha = lerp_f32(0.08 + 0.34 * shadow_frac, 0.22 + 0.52 * shadow_frac, t);
            let sc = IssColor::rgba(14, 15, 18, (alpha * 255.0).round() as u8);
            layer_style = layer_style.drop_shadow_custom(0.0, dy, blur_r, sc);
        }

        // Live GPU 3D perspective + rotate-y / rotate-x tilt
        let tilt_t = self.tilt_sp.value.clamp(0.0, 1.0);
        if tilt_t > 0.002 {
            let rot_y = 14.0 * tilt_t + self.parallax_x_sp.value * 7.0 * tilt_t;
            let rot_x = 7.0 * tilt_t - self.parallax_y_sp.value * 6.0 * tilt_t;
            layer_style = layer_style
                .perspective_px(620.0)
                .rotate_y(rot_y)
                .rotate_x(rot_x);
        }

        let live_disc = box_tw(layer_disc_content, &layer_style);

        // Generous 300x300 mix-blend + group-opacity carrier around the 154px disc so
        // 20px blur, 100% drop-shadow, and 3D tilt never clip against blend bounds.
        let opacity_alpha = (self.opacity_sp.value / 100.0).clamp(0.0, 1.0);
        let carrier_style = self
            .blend
            .apply_style(IssStyle::new().merge(tw!(
                "w-[300px] h-[300px] items-center justify-center"
            )))
            .opacity_f32(opacity_alpha);

        let blended_layer = box_tw(live_disc, &carrier_style);

        // Isolated center stage so mix-blend-mode samples the calibration backdrop cleanly.
        box_tw(
            stack_tw(
                [
                    box_tw(
                        reference_backdrop,
                        tw!("w-[300px] h-[300px] items-center justify-center"),
                    ),
                    blended_layer,
                ],
                tw!("w-[300px] h-[300px]"),
            ),
            tw!("w-[300px] h-[300px] isolate items-center justify-center"),
        )
    }

    fn view_theme_pill(&self) -> Element<'_, Message> {
        let t = self.theme_sp.value.clamp(0.0, 1.0);
        let pal = Palette::lerp(t);

        let shell_bg = color_to_iss(pal.pill_bg);
        let shell_border = color_to_iss(pal.pill_border);
        let active_bg = color_to_iss(pal.active_pill);
        let active_fg = color_to_iss(pal.active_pill_text);
        let idle_fg = color_to_iss(pal.text_secondary);

        let make_seg = |label: &'static str, active: bool, target_ink: bool| -> Element<'_, Message> {
            let mut btn_style = IssStyle::new().merge(tw!("px-3 py-1 rounded-full"));
            if active {
                btn_style = btn_style.bg(active_bg);
            } else {
                btn_style = btn_style.bg_transparent();
            }
            let text_style = IssStyle::new()
                .merge(tw!("text-[11px] font-medium tracking-tight"))
                .text_color(if active { active_fg } else { idle_fg });

            button(text_tw(label, &text_style))
                .on_press(Message::SetInkMode(target_ink))
                .tw(&btn_style)
        };

        box_tw(
            row_tw(
                [
                    make_seg("Paper", !self.ink_mode, false),
                    make_seg("Ink", self.ink_mode, true),
                ],
                tw!("items-center gap-0.5"),
            ),
            IssStyle::new()
                .merge(tw!("p-1 rounded-full border shadow-xs"))
                .bg(shell_bg)
                .border_color(shell_border),
        )
    }
}

fn name_expand_target(name: &str) -> f32 {
    let len = name.chars().count();
    if len <= 6 {
        0.0
    } else {
        ((len - 6) as f32 / (MAX_NAME_CHARS - 6) as f32).clamp(0.0, 1.0)
    }
}

// ============================================================================
// Palette (SANROKstudio "Ink & Paper": ZERO purple, ZERO green)
// ============================================================================

#[derive(Clone, Copy)]
struct Palette {
    bg: Color,
    grid_line: Color,
    grid_cross: Color,
    guide_ring: Color,
    pill_bg: Color,
    pill_hover: Color,
    pill_border: Color,
    pill_border_hover: Color,
    pill_border_focus: Color,
    pill_shadow: Color,
    fill_track: Color,
    fill_track_active: Color,
    fill_tip: Color,
    active_pill: Color,
    active_pill_text: Color,
    text_primary: Color,
    text_secondary: Color,
    text_muted: Color,
    dot_off_ring: Color,
    accent_dot: Color,
    accent_halo: Color,
    detent_tick: Color,
}

impl Palette {
    fn paper() -> Self {
        Self {
            bg: hex(0xF7F6F3),
            grid_line: Color::from_rgba8(24, 24, 27, 0.042),
            grid_cross: Color::from_rgba8(24, 24, 27, 0.11),
            guide_ring: Color::from_rgba8(24, 24, 27, 0.065),
            pill_bg: hex(0xFCFBF8),
            pill_hover: hex(0xF1EFE9),
            pill_border: hex(0xDDDAD1),
            pill_border_hover: hex(0xC4C0B6),
            pill_border_focus: hex(0x18181B),
            pill_shadow: Color::from_rgba8(24, 24, 27, 0.06),
            fill_track: hex(0xE8E5DD),
            fill_track_active: hex(0xDCD8CE),
            fill_tip: hex(0x18181B),
            active_pill: hex(0x18181B),
            active_pill_text: hex(0xFAFAFA),
            text_primary: hex(0x18181B),
            text_secondary: hex(0x6C6A64),
            text_muted: hex(0x9C9991),
            dot_off_ring: hex(0xBDB8AD),
            accent_dot: hex(0xD95A2B),
            accent_halo: Color::from_rgba8(217, 90, 43, 0.22),
            detent_tick: Color::from_rgba8(24, 24, 27, 0.18),
        }
    }

    fn ink() -> Self {
        Self {
            bg: hex(0x141619),
            grid_line: Color::from_rgba8(236, 234, 228, 0.032),
            grid_cross: Color::from_rgba8(236, 234, 228, 0.095),
            guide_ring: Color::from_rgba8(236, 234, 228, 0.06),
            pill_bg: hex(0x1B1E23),
            pill_hover: hex(0x23272F),
            pill_border: hex(0x2C3039),
            pill_border_hover: hex(0x3F4552),
            pill_border_focus: hex(0xFAFAFA),
            pill_shadow: Color::from_rgba8(6, 7, 9, 0.44),
            fill_track: hex(0x282D36),
            fill_track_active: hex(0x343A46),
            fill_tip: hex(0xFAFAFA),
            active_pill: hex(0xFAFAFA),
            active_pill_text: hex(0x18181B),
            text_primary: hex(0xECEAE4),
            text_secondary: hex(0x9296A0),
            text_muted: hex(0x5E626C),
            dot_off_ring: hex(0x494E5A),
            accent_dot: hex(0xE56B3C),
            accent_halo: Color::from_rgba8(229, 107, 60, 0.26),
            detent_tick: Color::from_rgba8(236, 234, 228, 0.20),
        }
    }

    fn lerp(t: f32) -> Self {
        let a = Self::paper();
        let b = Self::ink();
        Self {
            bg: lerp_color(a.bg, b.bg, t),
            grid_line: lerp_color(a.grid_line, b.grid_line, t),
            grid_cross: lerp_color(a.grid_cross, b.grid_cross, t),
            guide_ring: lerp_color(a.guide_ring, b.guide_ring, t),
            pill_bg: lerp_color(a.pill_bg, b.pill_bg, t),
            pill_hover: lerp_color(a.pill_hover, b.pill_hover, t),
            pill_border: lerp_color(a.pill_border, b.pill_border, t),
            pill_border_hover: lerp_color(a.pill_border_hover, b.pill_border_hover, t),
            pill_border_focus: lerp_color(a.pill_border_focus, b.pill_border_focus, t),
            pill_shadow: lerp_color(a.pill_shadow, b.pill_shadow, t),
            fill_track: lerp_color(a.fill_track, b.fill_track, t),
            fill_track_active: lerp_color(a.fill_track_active, b.fill_track_active, t),
            fill_tip: lerp_color(a.fill_tip, b.fill_tip, t),
            active_pill: lerp_color(a.active_pill, b.active_pill, t),
            active_pill_text: lerp_color(a.active_pill_text, b.active_pill_text, t),
            text_primary: lerp_color(a.text_primary, b.text_primary, t),
            text_secondary: lerp_color(a.text_secondary, b.text_secondary, t),
            text_muted: lerp_color(a.text_muted, b.text_muted, t),
            dot_off_ring: lerp_color(a.dot_off_ring, b.dot_off_ring, t),
            accent_dot: lerp_color(a.accent_dot, b.accent_dot, t),
            accent_halo: lerp_color(a.accent_halo, b.accent_halo, t),
            detent_tick: lerp_color(a.detent_tick, b.detent_tick, t),
        }
    }
}

fn hex(rgb: u32) -> Color {
    Color::from_rgb8(
        ((rgb >> 16) & 0xFF) as u8,
        ((rgb >> 8) & 0xFF) as u8,
        (rgb & 0xFF) as u8,
    )
}

fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: lerp_f32(a.r, b.r, t),
        g: lerp_f32(a.g, b.g, t),
        b: lerp_f32(a.b, b.b, t),
        a: lerp_f32(a.a, b.a, t),
    }
}

fn with_alpha(c: Color, factor: f32) -> Color {
    Color {
        a: (c.a * factor).clamp(0.0, 1.0),
        ..c
    }
}

fn color_to_iss(c: Color) -> IssColor {
    IssColor::rgba(
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

// ============================================================================
// Radial Geometry Layout & Polar Hit-Testing
// ============================================================================

#[derive(Clone, Copy)]
struct ArcSpan {
    r_mid: f32,
    half_w: f32,
    start: f32, // radians
    end: f32,   // radians, always > start
}

impl ArcSpan {
    fn from_deg(r_mid: f32, half_w: f32, start_deg: f32, end_deg: f32) -> Self {
        Self {
            r_mid,
            half_w,
            start: start_deg.to_radians(),
            end: end_deg.to_radians(),
        }
    }

    fn mid(&self) -> f32 {
        0.5 * (self.start + self.end)
    }

    fn len(&self) -> f32 {
        self.end - self.start
    }

    fn point_at(&self, center: Point, angle: f32, radial_offset: f32) -> Point {
        let r = self.r_mid + radial_offset;
        Point::new(center.x + r * angle.cos(), center.y + r * angle.sin())
    }

    fn contains(&self, center: Point, p: Point) -> bool {
        let dx = p.x - center.x;
        let dy = p.y - center.y;
        let r = dx.hypot(dy);
        let a = dy.atan2(dx);

        if (r - self.r_mid).abs() <= self.half_w && angle_in_range(a, self.start, self.end) {
            return true;
        }
        // Check semicircular start & end caps
        let c_start = self.point_at(center, self.start, 0.0);
        if (p.x - c_start.x).hypot(p.y - c_start.y) <= self.half_w {
            return true;
        }
        let c_end = self.point_at(center, self.end, 0.0);
        (p.x - c_end.x).hypot(p.y - c_end.y) <= self.half_w
    }

    /// Projects a pointer point onto normalized progress `[0.0, 1.0]` along the arc spine.
    fn fraction_for_point(&self, center: Point, p: Point) -> f32 {
        let dx = p.x - center.x;
        let dy = p.y - center.y;
        let a = dy.atan2(dx);
        let mid = self.mid();
        let delta = wrap_angle_delta(a - mid);
        let half_span = 0.5 * self.len();
        ((delta + half_span) / self.len().max(0.001)).clamp(0.0, 1.0)
    }
}

fn wrap_angle_delta(mut d: f32) -> f32 {
    while d > PI {
        d -= TAU;
    }
    while d < -PI {
        d += TAU;
    }
    d
}

fn angle_in_range(a: f32, start: f32, end: f32) -> bool {
    let mid = 0.5 * (start + end);
    let half = 0.5 * (end - start);
    wrap_angle_delta(a - mid).abs() <= half
}

struct DialGeometry {
    center: Point,
    opacity: ArcSpan,
    blur: ArcSpan,
    blend: ArcSpan,
    snap: ArcSpan,
    name: ArcSpan,
    effects: ArcSpan,
    shadow: ArcSpan,
    tilt_3d: ArcSpan,
    tint: ArcSpan,
    contrast: ArcSpan,
}

impl DialGeometry {
    fn compute(bounds: Rectangle, effects_t: f32, name_expand_t: f32) -> Self {
        // Optically center the whole instrument as the left outer arc blooms open.
        let center = Point::new(
            bounds.x + bounds.width * 0.5 + 26.0 * effects_t,
            bounds.y + bounds.height * 0.5,
        );

        let name_extra = 28.0 * name_expand_t;

        // Inner ring: R=216, half_w=27 (cap angular extension ~7.2 deg, clean 3.6 deg air gaps)
        let opacity = ArcSpan::from_deg(R_INNER, HALF_W_INNER, -146.0, -100.0);
        let blur = ArcSpan::from_deg(R_INNER, HALF_W_INNER, -82.0, -36.0);
        let blend = ArcSpan::from_deg(R_INNER, HALF_W_INNER, -19.0, 41.0);
        let snap = ArcSpan::from_deg(R_INNER, HALF_W_INNER, 59.0, 70.0);
        let name = ArcSpan::from_deg(R_INNER, HALF_W_INNER, 88.0, 106.0 + name_extra);
        let effects = ArcSpan::from_deg(
            R_INNER,
            HALF_W_INNER,
            124.0 + name_extra,
            142.0 + name_extra,
        );

        // Outer concentric arc: springs smoothly outward from R_INNER -> R_OUTER
        let r_out = lerp_f32(R_INNER + 8.0, R_OUTER, effects_t);
        let hw_out = lerp_f32(HALF_W_OUTER * 0.88, HALF_W_OUTER, effects_t);
        let sweep_bias = (1.0 - effects_t) * 8.0;

        let shadow = ArcSpan::from_deg(r_out, hw_out, 108.0 + sweep_bias, 142.0 + sweep_bias);
        let tilt_3d = ArcSpan::from_deg(r_out, hw_out, 155.0 + sweep_bias, 171.0 + sweep_bias);
        let tint = ArcSpan::from_deg(r_out, hw_out, 184.0 + sweep_bias, 218.0 + sweep_bias);
        let contrast = ArcSpan::from_deg(r_out, hw_out, 231.0 + sweep_bias, 263.0 + sweep_bias);

        Self {
            center,
            opacity,
            blur,
            blend,
            snap,
            name,
            effects,
            shadow,
            tilt_3d,
            tint,
            contrast,
        }
    }

    fn hit_test(&self, p: Point, effects_interactive: bool) -> Option<ControlId> {
        if effects_interactive {
            if self.shadow.contains(self.center, p) {
                return Some(ControlId::Shadow);
            }
            if self.tilt_3d.contains(self.center, p) {
                return Some(ControlId::Tilt3d);
            }
            if self.tint.contains(self.center, p) {
                return Some(ControlId::Tint);
            }
            if self.contrast.contains(self.center, p) {
                return Some(ControlId::Contrast);
            }
        }
        if self.opacity.contains(self.center, p) {
            return Some(ControlId::Opacity);
        }
        if self.blur.contains(self.center, p) {
            return Some(ControlId::Blur);
        }
        if self.blend.contains(self.center, p) {
            return Some(ControlId::Blend);
        }
        if self.snap.contains(self.center, p) {
            return Some(ControlId::Snap);
        }
        if self.name.contains(self.center, p) {
            return Some(ControlId::Name);
        }
        if self.effects.contains(self.center, p) {
            return Some(ControlId::Effects);
        }
        None
    }

    fn blend_segment_center(&self, idx_f: f32) -> f32 {
        // 4 equal segments nested smoothly inside the blend capsule
        let usable_start = self.blend.start - 0.04;
        let usable_end = self.blend.end + 0.04;
        let step = (usable_end - usable_start) / 4.0;
        usable_start + step * (idx_f + 0.5)
    }

    fn blend_segment_from_point(&self, p: Point) -> BlendMode {
        let f = self.blend.fraction_for_point(self.center, p);
        let idx = ((f * 4.0).floor() as usize).min(3);
        BlendMode::from_index(idx)
    }

    fn tint_segment_center(&self, idx_f: f32) -> f32 {
        let usable_start = self.tint.start - 0.025;
        let usable_end = self.tint.end + 0.025;
        let step = (usable_end - usable_start) / 3.0;
        usable_start + step * (idx_f + 0.5)
    }

    fn tint_segment_from_point(&self, p: Point) -> TintMode {
        let f = self.tint.fraction_for_point(self.center, p);
        let idx = ((f * 3.0).floor() as usize).min(2);
        TintMode::from_index(idx)
    }
}

// ============================================================================
// Analytical Anti-Aliased Pure-GPU Mesh Builder (`Mesh::Solid`)
// ============================================================================

struct MeshBuilder {
    vertices: Vec<SolidVertex2D>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    fn with_capacity(verts: usize, inds: usize) -> Self {
        Self {
            vertices: Vec::with_capacity(verts),
            indices: Vec::with_capacity(inds),
        }
    }

    #[inline]
    fn push_vertex(&mut self, x: f32, y: f32, color: gfx_color::Packed) -> u32 {
        let idx = self.vertices.len() as u32;
        self.vertices.push(SolidVertex2D {
            position: [x, y],
            color,
        });
        idx
    }

    #[inline]
    fn push_tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.push(a);
        self.indices.push(b);
        self.indices.push(c);
    }

    fn push_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        if color.a <= 0.0005 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let c = gfx_color::pack(color);
        let v0 = self.push_vertex(x, y, c);
        let v1 = self.push_vertex(x + w, y, c);
        let v2 = self.push_vertex(x + w, y + h, c);
        let v3 = self.push_vertex(x, y + h, c);
        self.push_tri(v0, v1, v2);
        self.push_tri(v0, v2, v3);
    }

    fn fill_disc(&mut self, cx: f32, cy: f32, radius: f32, color: Color, aa_px: f32) {
        if color.a <= 0.0005 || radius <= 0.0 {
            return;
        }
        let steps = ((radius * 1.4).ceil() as usize).clamp(18, 48);
        let c_solid = gfx_color::pack(color);
        let c_clear = gfx_color::pack(Color { a: 0.0, ..color });

        let inner_r = (radius - aa_px * 0.5).max(0.0);
        let outer_r = radius + aa_px * 0.5;
        let center_v = self.push_vertex(cx, cy, c_solid);

        let base = self.vertices.len() as u32;
        for i in 0..steps {
            let a = (i as f32 / steps as f32) * TAU;
            let (sa, ca) = a.sin_cos();
            self.push_vertex(cx + inner_r * ca, cy + inner_r * sa, c_solid);
            self.push_vertex(cx + outer_r * ca, cy + outer_r * sa, c_clear);
        }
        for i in 0..steps {
            let next = (i + 1) % steps;
            let i0 = base + (i * 2) as u32;
            let o0 = i0 + 1;
            let i1 = base + (next * 2) as u32;
            let o1 = i1 + 1;
            self.push_tri(center_v, i0, i1);
            self.push_tri(i0, o0, o1);
            self.push_tri(i0, o1, i1);
        }
    }

    fn stroke_circle(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        stroke_w: f32,
        color: Color,
        aa_px: f32,
    ) {
        if color.a <= 0.0005 || radius <= 0.0 || stroke_w <= 0.0 {
            return;
        }
        let steps = ((radius * 0.45).ceil() as usize).clamp(32, 128);
        let c_solid = gfx_color::pack(color);
        let c_clear = gfx_color::pack(Color { a: 0.0, ..color });

        let half = stroke_w * 0.5;
        let r0 = (radius - half - aa_px).max(0.0);
        let r1 = (radius - half).max(0.0);
        let r2 = radius + half;
        let r3 = radius + half + aa_px;

        let base = self.vertices.len() as u32;
        for i in 0..steps {
            let a = (i as f32 / steps as f32) * TAU;
            let (sa, ca) = a.sin_cos();
            self.push_vertex(cx + r0 * ca, cy + r0 * sa, c_clear);
            self.push_vertex(cx + r1 * ca, cy + r1 * sa, c_solid);
            self.push_vertex(cx + r2 * ca, cy + r2 * sa, c_solid);
            self.push_vertex(cx + r3 * ca, cy + r3 * sa, c_clear);
        }
        for i in 0..steps {
            let next = (i + 1) % steps;
            let a = base + (i * 4) as u32;
            let b = base + (next * 4) as u32;
            for band in 0..3u32 {
                self.push_tri(a + band, a + band + 1, b + band + 1);
                self.push_tri(a + band, b + band + 1, b + band);
            }
        }
    }

    fn stroke_segment(&mut self, p0: Point, p1: Point, width: f32, color: Color, aa_px: f32) {
        if color.a <= 0.0005 || width <= 0.0 {
            return;
        }
        let dx = p1.x - p0.x;
        let dy = p1.y - p0.y;
        let len = dx.hypot(dy);
        if len < 0.001 {
            return;
        }
        let nx = -dy / len;
        let ny = dx / len;
        let hw = width * 0.5;

        let c_solid = gfx_color::pack(color);
        let c_clear = gfx_color::pack(Color { a: 0.0, ..color });

        let offsets = [-(hw + aa_px), -hw, hw, hw + aa_px];
        let colors = [c_clear, c_solid, c_solid, c_clear];

        let base = self.vertices.len() as u32;
        for (&off, &col) in offsets.iter().zip(colors.iter()) {
            self.push_vertex(p0.x + nx * off, p0.y + ny * off, col);
            self.push_vertex(p1.x + nx * off, p1.y + ny * off, col);
        }
        for band in 0..3u32 {
            let a0 = base + band * 2;
            let a1 = a0 + 1;
            let b0 = base + (band + 1) * 2;
            let b1 = b0 + 1;
            self.push_tri(a0, b0, b1);
            self.push_tri(a0, b1, a1);
        }
    }

    /// Generates the closed perimeter ring `[(pos, outward_normal)]` of a stadium-capped
    /// curved arc capsule.
    fn arc_capsule_contour(center: Point, span: ArcSpan) -> Vec<(Point, Vector)> {
        let arc_steps = ((span.len().to_degrees() / 2.2).ceil() as usize).clamp(8, 64);
        let cap_steps = 14usize;
        let r_out = span.r_mid + span.half_w;
        let r_in = (span.r_mid - span.half_w).max(1.0);

        let mut pts = Vec::with_capacity(arc_steps * 2 + cap_steps * 2 + 4);

        // 1. Outer arc: start -> end
        for i in 0..=arc_steps {
            let t = i as f32 / arc_steps as f32;
            let a = lerp_f32(span.start, span.end, t);
            let (sa, ca) = a.sin_cos();
            pts.push((
                Point::new(center.x + r_out * ca, center.y + r_out * sa),
                Vector::new(ca, sa),
            ));
        }

        // 2. End semicircle cap
        let c_end = span.point_at(center, span.end, 0.0);
        for i in 1..cap_steps {
            let t = i as f32 / cap_steps as f32;
            let phi = span.end + t * PI;
            let (sp, cp) = phi.sin_cos();
            pts.push((
                Point::new(c_end.x + span.half_w * cp, c_end.y + span.half_w * sp),
                Vector::new(cp, sp),
            ));
        }

        // 3. Inner arc: end -> start
        for i in 0..=arc_steps {
            let t = i as f32 / arc_steps as f32;
            let a = lerp_f32(span.end, span.start, t);
            let (sa, ca) = a.sin_cos();
            pts.push((
                Point::new(center.x + r_in * ca, center.y + r_in * sa),
                Vector::new(-ca, -sa),
            ));
        }

        // 4. Start semicircle cap
        let c_start = span.point_at(center, span.start, 0.0);
        for i in 1..cap_steps {
            let t = i as f32 / cap_steps as f32;
            let phi = span.start + PI + t * PI;
            let (sp, cp) = phi.sin_cos();
            pts.push((
                Point::new(c_start.x + span.half_w * cp, c_start.y + span.half_w * sp),
                Vector::new(cp, sp),
            ));
        }

        pts
    }

    fn fill_arc_capsule(&mut self, center: Point, span: ArcSpan, color: Color, aa_px: f32) {
        if color.a <= 0.0005 || span.half_w <= 0.0 {
            return;
        }
        let c_solid = gfx_color::pack(color);
        let c_clear = gfx_color::pack(Color { a: 0.0, ..color });

        let arc_steps = ((span.len().to_degrees() / 2.2).ceil() as usize).clamp(8, 64);
        let cap_steps = 14usize;
        let r_out = span.r_mid + span.half_w;
        let r_in = (span.r_mid - span.half_w).max(1.0);

        // Annular body quad strip (100% convex quads, handles any arc span cleanly)
        if span.len() > 0.0005 {
            let base = self.vertices.len() as u32;
            for i in 0..=arc_steps {
                let t = i as f32 / arc_steps as f32;
                let a = lerp_f32(span.start, span.end, t);
                let (sa, ca) = a.sin_cos();
                self.push_vertex(center.x + r_out * ca, center.y + r_out * sa, c_solid);
                self.push_vertex(center.x + r_in * ca, center.y + r_in * sa, c_solid);
            }
            for i in 0..arc_steps {
                let a = base + (i * 2) as u32;
                self.push_tri(a, a + 2, a + 3);
                self.push_tri(a, a + 3, a + 1);
            }
        }

        // Start & end semicircle caps (convex fans)
        let c_end = span.point_at(center, span.end, 0.0);
        let end_center = self.push_vertex(c_end.x, c_end.y, c_solid);
        let end_base = self.vertices.len() as u32;
        for i in 0..=cap_steps {
            let phi = span.end + (i as f32 / cap_steps as f32) * PI;
            let (sp, cp) = phi.sin_cos();
            self.push_vertex(
                c_end.x + span.half_w * cp,
                c_end.y + span.half_w * sp,
                c_solid,
            );
        }
        for i in 0..cap_steps {
            self.push_tri(end_center, end_base + i as u32, end_base + i as u32 + 1);
        }

        let c_start = span.point_at(center, span.start, 0.0);
        let start_center = self.push_vertex(c_start.x, c_start.y, c_solid);
        let start_base = self.vertices.len() as u32;
        for i in 0..=cap_steps {
            let phi = span.start + PI + (i as f32 / cap_steps as f32) * PI;
            let (sp, cp) = phi.sin_cos();
            self.push_vertex(
                c_start.x + span.half_w * cp,
                c_start.y + span.half_w * sp,
                c_solid,
            );
        }
        for i in 0..cap_steps {
            self.push_tri(
                start_center,
                start_base + i as u32,
                start_base + i as u32 + 1,
            );
        }

        // Analytical 1px anti-aliasing outer skirt
        if aa_px > 0.0 {
            let contour = Self::arc_capsule_contour(center, span);
            let n = contour.len();
            let base = self.vertices.len() as u32;
            for &(pt, norm) in &contour {
                self.push_vertex(pt.x, pt.y, c_solid);
                self.push_vertex(pt.x + norm.x * aa_px, pt.y + norm.y * aa_px, c_clear);
            }
            for i in 0..n {
                let next = (i + 1) % n;
                let a = base + (i * 2) as u32;
                let b = base + (next * 2) as u32;
                self.push_tri(a, a + 1, b + 1);
                self.push_tri(a, b + 1, b);
            }
        }
    }

    fn stroke_arc_capsule(
        &mut self,
        center: Point,
        span: ArcSpan,
        stroke_w: f32,
        color: Color,
        aa_px: f32,
    ) {
        if color.a <= 0.0005 || stroke_w <= 0.0 {
            return;
        }
        let contour = Self::arc_capsule_contour(center, span);
        let n = contour.len();
        let half = stroke_w * 0.5;
        let c_solid = gfx_color::pack(color);
        let c_clear = gfx_color::pack(Color { a: 0.0, ..color });

        let offsets = [-(half + aa_px), -half, half, half + aa_px];
        let cols = [c_clear, c_solid, c_solid, c_clear];

        let base = self.vertices.len() as u32;
        for &(pt, norm) in &contour {
            for (&off, &col) in offsets.iter().zip(cols.iter()) {
                self.push_vertex(pt.x + norm.x * off, pt.y + norm.y * off, col);
            }
        }
        for i in 0..n {
            let next = (i + 1) % n;
            let a = base + (i * 4) as u32;
            let b = base + (next * 4) as u32;
            for band in 0..3u32 {
                self.push_tri(a + band, a + band + 1, b + band + 1);
                self.push_tri(a + band, b + band + 1, b + band);
            }
        }
    }

    fn fill_arc_shadow(
        &mut self,
        center: Point,
        span: ArcSpan,
        offset_y: f32,
        feather: f32,
        color: Color,
    ) {
        if color.a <= 0.0005 {
            return;
        }
        let shifted = Point::new(center.x, center.y + offset_y);
        self.fill_arc_capsule(shifted, span, color, feather);
    }

    fn finish(self, clip_bounds: Rectangle) -> Option<Mesh> {
        if self.indices.is_empty() {
            return None;
        }
        Some(Mesh::Solid {
            buffers: Indexed {
                vertices: self.vertices,
                indices: self.indices,
            },
            transformation: Transformation::IDENTITY,
            clip_bounds,
        })
    }
}

// ============================================================================
// Radial Workspace Widget (Background Grid + Live ISS Stage + Radial Rings)
// ============================================================================

struct DialSnapshot {
    theme_t: f32,
    effects_t: f32,
    effects_open: bool,
    opacity: f32,
    opacity_vis: f32,
    blur: f32,
    blur_vis: f32,
    blend_vis: f32,
    snap: bool,
    snap_t: f32,
    layer_name: String,
    editing_name: bool,
    name_expand_t: f32,
    shadow: f32,
    shadow_vis: f32,
    contrast: f32,
    contrast_vis: f32,
    tint: TintMode,
    tint_vis: f32,
    tilt_3d: bool,
    tilt_t: f32,
    hover: [f32; ControlId::COUNT],
    is_animating: bool,
}

#[derive(Debug, Default)]
struct DialState {
    dragging: Option<ControlId>,
    hovered: Option<ControlId>,
}

struct RadialWorkspaceWidget<'a> {
    snapshot: DialSnapshot,
    center_stage: Element<'a, Message>,
    theme_pill: Element<'a, Message>,
}

impl<'a> Widget<Message, Theme, iced::Renderer> for RadialWorkspaceWidget<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<DialState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(DialState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.center_stage), Tree::new(&self.theme_pill)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.center_stage, &self.theme_pill]);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = limits.max();
        let bounds = Rectangle::new(Point::ORIGIN, size);
        let geom = DialGeometry::compute(
            bounds,
            self.snapshot.effects_t,
            self.snapshot.name_expand_t,
        );

        // Child 0: Center Live GPU Layer Stage (300x300 centered on dial center)
        let stage_limits = layout::Limits::new(Size::ZERO, Size::new(300.0, 300.0));
        let mut stage_node =
            self.center_stage
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &stage_limits);
        let stage_size = stage_node.size();
        stage_node.move_to_mut(Point::new(
            geom.center.x - stage_size.width * 0.5,
            geom.center.y - stage_size.height * 0.5,
        ));

        // Child 1: Quiet bottom-left Paper / Ink toggle pill
        let pill_limits = layout::Limits::new(Size::ZERO, Size::new(220.0, 48.0));
        let mut pill_node =
            self.theme_pill
                .as_widget_mut()
                .layout(&mut tree.children[1], renderer, &pill_limits);
        let pill_size = pill_node.size();
        pill_node.move_to_mut(Point::new(28.0, (size.height - pill_size.height - 26.0).max(16.0)));

        layout::Node::with_children(size, vec![stage_node, pill_node])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let mut children = layout.children();
        if let Some(stage_layout) = children.next() {
            self.center_stage.as_widget_mut().operate(
                &mut tree.children[0],
                stage_layout,
                renderer,
                operation,
            );
        }
        if let Some(pill_layout) = children.next() {
            self.theme_pill.as_widget_mut().operate(
                &mut tree.children[1],
                pill_layout,
                renderer,
                operation,
            );
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let mut children_layout = layout.children();
        let stage_layout = children_layout.next().expect("stage child layout");
        let pill_layout = children_layout.next().expect("theme pill child layout");

        // 1. Let the bottom-left Paper / Ink pill handle pointer clicks first.
        let cursor_over_theme_pill = cursor.is_over(pill_layout.bounds());
        self.theme_pill.as_widget_mut().update(
            &mut tree.children[1],
            event,
            pill_layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        // Forward events to center stage too so ISS widgets keep internal state fresh.
        self.center_stage.as_widget_mut().update(
            &mut tree.children[0],
            event,
            stage_layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        // 2. Drive smooth spring animations strictly on `RedrawRequested(now)`,
        //    settling to `RedrawRequest::Wait` (0% idle CPU) when all springs settle.
        if let Event::Window(iced::window::Event::RedrawRequested(now)) = event {
            if self.snapshot.is_animating {
                shell.publish(Message::Tick(*now));
                shell.request_redraw();
            }
            return;
        }

        let state = tree.state.downcast_mut::<DialState>();
        let geom = DialGeometry::compute(
            bounds,
            self.snapshot.effects_t,
            self.snapshot.name_expand_t,
        );
        let outer_interactive = self.snapshot.effects_t > 0.35;

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(pos) = cursor.position() {
                    if let Some(drag_id) = state.dragging {
                        emit_drag_update(&geom, drag_id, pos, shell);
                        shell.request_redraw();
                        return;
                    }

                    let next_hover = if cursor_over_theme_pill {
                        None
                    } else {
                        geom.hit_test(pos, outer_interactive)
                    };
                    if next_hover != state.hovered {
                        state.hovered = next_hover;
                        shell.publish(Message::SetHover(next_hover));
                        shell.request_redraw();
                    }

                    // Subtle 3D tilt pointer parallax over the center stage when 3D tilt is ON.
                    if self.snapshot.tilt_3d {
                        let dx = (pos.x - geom.center.x) / 170.0;
                        let dy = (pos.y - geom.center.y) / 170.0;
                        if dx.hypot(dy) <= 1.25 {
                            shell.publish(Message::SetParallax(
                                dx.clamp(-1.0, 1.0),
                                dy.clamp(-1.0, 1.0),
                            ));
                        } else {
                            shell.publish(Message::SetParallax(0.0, 0.0));
                        }
                    }
                } else if state.hovered.is_some() {
                    state.hovered = None;
                    shell.publish(Message::SetHover(None));
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if cursor_over_theme_pill {
                    if self.snapshot.editing_name {
                        shell.publish(Message::FocusName(false));
                    }
                    return;
                }
                let Some(pos) = cursor.position() else {
                    return;
                };
                match geom.hit_test(pos, outer_interactive) {
                    Some(ControlId::Opacity) => {
                        if self.snapshot.editing_name {
                            shell.publish(Message::FocusName(false));
                        }
                        state.dragging = Some(ControlId::Opacity);
                        emit_drag_update(&geom, ControlId::Opacity, pos, shell);
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Some(ControlId::Blur) => {
                        if self.snapshot.editing_name {
                            shell.publish(Message::FocusName(false));
                        }
                        state.dragging = Some(ControlId::Blur);
                        emit_drag_update(&geom, ControlId::Blur, pos, shell);
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Some(ControlId::Blend) => {
                        if self.snapshot.editing_name {
                            shell.publish(Message::FocusName(false));
                        }
                        state.dragging = Some(ControlId::Blend);
                        shell.publish(Message::SelectBlend(geom.blend_segment_from_point(pos)));
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Some(ControlId::Snap) => {
                        if self.snapshot.editing_name {
                            shell.publish(Message::FocusName(false));
                        }
                        shell.publish(Message::ToggleSnap);
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Some(ControlId::Name) => {
                        shell.publish(Message::FocusName(true));
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Some(ControlId::Effects) => {
                        if self.snapshot.editing_name {
                            shell.publish(Message::FocusName(false));
                        }
                        shell.publish(Message::ToggleEffects);
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Some(ControlId::Shadow) => {
                        if self.snapshot.editing_name {
                            shell.publish(Message::FocusName(false));
                        }
                        state.dragging = Some(ControlId::Shadow);
                        emit_drag_update(&geom, ControlId::Shadow, pos, shell);
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Some(ControlId::Contrast) => {
                        if self.snapshot.editing_name {
                            shell.publish(Message::FocusName(false));
                        }
                        state.dragging = Some(ControlId::Contrast);
                        emit_drag_update(&geom, ControlId::Contrast, pos, shell);
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Some(ControlId::Tint) => {
                        if self.snapshot.editing_name {
                            shell.publish(Message::FocusName(false));
                        }
                        state.dragging = Some(ControlId::Tint);
                        shell.publish(Message::SelectTint(geom.tint_segment_from_point(pos)));
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Some(ControlId::Tilt3d) => {
                        if self.snapshot.editing_name {
                            shell.publish(Message::FocusName(false));
                        }
                        shell.publish(Message::ToggleTilt3d);
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    None => {
                        if self.snapshot.editing_name {
                            shell.publish(Message::FocusName(false));
                            shell.request_redraw();
                        }
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging.take().is_some() {
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let Some(pos) = cursor.position() else {
                    return;
                };
                let dy = match *delta {
                    mouse::ScrollDelta::Lines { y, .. } => y,
                    mouse::ScrollDelta::Pixels { y, .. } => y / 24.0,
                };
                if dy.abs() < 0.01 {
                    return;
                }
                let sign = dy.signum();
                match geom.hit_test(pos, outer_interactive) {
                    Some(ControlId::Opacity) => {
                        let step = if self.snapshot.snap { 10.0 } else { 3.0 };
                        shell.publish(Message::SetOpacity(self.snapshot.opacity + sign * step));
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Some(ControlId::Blur) => {
                        let step = if self.snapshot.snap { 2.0 } else { 0.8 };
                        shell.publish(Message::SetBlur(self.snapshot.blur + sign * step));
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Some(ControlId::Shadow) => {
                        let step = if self.snapshot.snap { 10.0 } else { 4.0 };
                        shell.publish(Message::SetShadow(self.snapshot.shadow + sign * step));
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Some(ControlId::Contrast) => {
                        let step = if self.snapshot.snap { 10.0 } else { 4.0 };
                        shell.publish(Message::SetContrast(self.snapshot.contrast + sign * step));
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    _ => {}
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                modifiers,
                text,
                ..
            }) if self.snapshot.editing_name => match key {
                Key::Named(Named::Enter) | Key::Named(Named::Escape) => {
                    shell.publish(Message::FocusName(false));
                    shell.capture_event();
                    shell.request_redraw();
                }
                Key::Named(Named::Backspace) => {
                    shell.publish(Message::NameBackspace);
                    shell.capture_event();
                    shell.request_redraw();
                }
                _ => {
                    if !modifiers.command() && !modifiers.control() && !modifiers.alt() {
                        if let Some(s) = text {
                            for ch in s.chars() {
                                if !ch.is_control() {
                                    shell.publish(Message::NamePushChar(ch));
                                }
                            }
                            shell.capture_event();
                            shell.request_redraw();
                        }
                    }
                }
            },
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<DialState>();
        if let Some(drag) = state.dragging {
            return match drag {
                ControlId::Opacity
                | ControlId::Blur
                | ControlId::Shadow
                | ControlId::Contrast => mouse::Interaction::Grabbing,
                _ => mouse::Interaction::Pointer,
            };
        }

        let mut children_layout = layout.children();
        let _stage_layout = children_layout.next();
        if let Some(pill_layout) = children_layout.next() {
            if cursor.is_over(pill_layout.bounds()) {
                return self.theme_pill.as_widget().mouse_interaction(
                    &tree.children[1],
                    pill_layout,
                    cursor,
                    viewport,
                    renderer,
                );
            }
        }

        if let Some(pos) = cursor.position() {
            let geom = DialGeometry::compute(
                layout.bounds(),
                self.snapshot.effects_t,
                self.snapshot.name_expand_t,
            );
            if let Some(id) = geom.hit_test(pos, self.snapshot.effects_t > 0.35) {
                return match id {
                    ControlId::Opacity
                    | ControlId::Blur
                    | ControlId::Shadow
                    | ControlId::Contrast => mouse::Interaction::Grab,
                    ControlId::Name => mouse::Interaction::Text,
                    _ => mouse::Interaction::Pointer,
                };
            }
        }

        mouse::Interaction::None
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let state = tree.state.downcast_ref::<DialState>();
        let pal = Palette::lerp(self.snapshot.theme_t);
        let geom = DialGeometry::compute(
            bounds,
            self.snapshot.effects_t,
            self.snapshot.name_expand_t,
        );

        // Pass 1: Paper / Ink archival backdrop + whisper-faint architectural dot/grid + guides.
        let mut bg_mesh = MeshBuilder::with_capacity(2048, 4096);
        draw_archival_background(&mut bg_mesh, bounds, geom.center, &pal, self.snapshot.effects_t);
        if let Some(m) = bg_mesh.finish(bounds) {
            mesh::Renderer::draw_mesh(renderer, m);
        }

        // Pass 2: Central Live GPU Layer Stage (real ISS v0.3 wgpu shaders).
        let mut children_layout = layout.children();
        let stage_layout = children_layout.next().expect("stage layout");
        let pill_layout = children_layout.next().expect("pill layout");

        self.center_stage.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            stage_layout,
            cursor,
            viewport,
        );

        // Pass 3: Sculptural Radial Control Ring (AA curved capsules, fills, sliding pills, dots).
        let mut ring_mesh = MeshBuilder::with_capacity(6144, 14336);
        draw_radial_rings_geometry(
            &mut ring_mesh,
            &geom,
            &self.snapshot,
            state.dragging,
            &pal,
        );
        if let Some(m) = ring_mesh.finish(bounds) {
            mesh::Renderer::draw_mesh(renderer, m);
        }

        // Pass 4: Crisp sans labels & tabular-nums readouts on every curved arc control.
        draw_radial_rings_text(renderer, bounds, &geom, &self.snapshot, &pal);

        // Pass 5: Quiet minimal bottom-left Paper / Ink toggle pill.
        self.theme_pill.as_widget().draw(
            &tree.children[1],
            renderer,
            theme,
            style,
            pill_layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        let mut children_layout = layout.children();
        let stage_layout = children_layout.next()?;
        self.center_stage.as_widget_mut().overlay(
            &mut tree.children[0],
            stage_layout,
            renderer,
            viewport,
            translation,
        )
    }
}

fn emit_drag_update(
    geom: &DialGeometry,
    id: ControlId,
    pos: Point,
    shell: &mut Shell<'_, Message>,
) {
    match id {
        ControlId::Opacity => {
            let f = geom.opacity.fraction_for_point(geom.center, pos);
            shell.publish(Message::SetOpacity(f * 100.0));
        }
        ControlId::Blur => {
            let f = geom.blur.fraction_for_point(geom.center, pos);
            shell.publish(Message::SetBlur(f * 20.0));
        }
        ControlId::Blend => {
            shell.publish(Message::SelectBlend(geom.blend_segment_from_point(pos)));
        }
        ControlId::Shadow => {
            let f = geom.shadow.fraction_for_point(geom.center, pos);
            shell.publish(Message::SetShadow(f * 100.0));
        }
        ControlId::Contrast => {
            let f = geom.contrast.fraction_for_point(geom.center, pos);
            shell.publish(Message::SetContrast(100.0 + f * 80.0));
        }
        ControlId::Tint => {
            shell.publish(Message::SelectTint(geom.tint_segment_from_point(pos)));
        }
        _ => {}
    }
}

// ============================================================================
// Procedural Vector Rendering: Archival Paper/Ink Grid & Curved Ring Controls
// ============================================================================

fn draw_archival_background(
    mesh: &mut MeshBuilder,
    bounds: Rectangle,
    center: Point,
    pal: &Palette,
    effects_t: f32,
) {
    // Base warm archival paper / deep matte slate-ink fill
    mesh.push_rect(bounds.x, bounds.y, bounds.width, bounds.height, pal.bg);

    // Whisper-faint archival drafting grid (40px minor lines, 160px subtle crosshairs)
    let step = 40.0_f32;
    let offset_x = (center.x % step + step) % step;
    let offset_y = (center.y % step + step) % step;

    let mut x = bounds.x + offset_x;
    while x < bounds.x + bounds.width {
        mesh.push_rect(x, bounds.y, 1.0, bounds.height, pal.grid_line);
        x += step;
    }
    let mut y = bounds.y + offset_y;
    while y < bounds.y + bounds.height {
        mesh.push_rect(bounds.x, y, bounds.width, 1.0, pal.grid_line);
        y += step;
    }

    // Subtle tiny architectural registration crosses every 2 grid cells
    let cross_step = step * 2.0;
    let cx0 = bounds.x + ((center.x % cross_step + cross_step) % cross_step);
    let cy0 = bounds.y + ((center.y % cross_step + cross_step) % cross_step);
    let mut gx = cx0;
    while gx < bounds.x + bounds.width {
        let mut gy = cy0;
        while gy < bounds.y + bounds.height {
            mesh.push_rect(gx - 3.0, gy, 7.0, 1.0, pal.grid_cross);
            mesh.push_rect(gx, gy - 3.0, 1.0, 7.0, pal.grid_cross);
            gy += cross_step;
        }
        gx += cross_step;
    }

    // Subtle concentric instrument guide circles framing the central stage
    mesh.stroke_circle(center.x, center.y, 146.0, 1.0, pal.guide_ring, 0.9);
    mesh.stroke_circle(
        center.x,
        center.y,
        R_INNER,
        1.0,
        with_alpha(pal.guide_ring, 0.55),
        0.9,
    );
    if effects_t > 0.02 {
        mesh.stroke_circle(
            center.x,
            center.y,
            lerp_f32(R_INNER + 8.0, R_OUTER, effects_t),
            1.0,
            with_alpha(pal.guide_ring, 0.55 * effects_t),
            0.9,
        );
    }

    // Cardinal micro-ticks around the inner reference moat (12, 3, 6, 9 o'clock)
    for k in 0..4 {
        let a = (k as f32) * FRAC_PI_2;
        let (sa, ca) = a.sin_cos();
        let p0 = Point::new(center.x + 141.0 * ca, center.y + 141.0 * sa);
        let p1 = Point::new(center.x + 151.0 * ca, center.y + 151.0 * sa);
        mesh.stroke_segment(p0, p1, 1.0, pal.grid_cross, 0.7);
    }
}

fn draw_radial_rings_geometry(
    mesh: &mut MeshBuilder,
    geom: &DialGeometry,
    snap: &DialSnapshot,
    dragging: Option<ControlId>,
    pal: &Palette,
) {
    // Subtle focus softening on inner ring when outer effects arc is open
    let inner_alpha = lerp_f32(1.0, 0.86, snap.effects_t);

    // 1. Opacity scrubber arc
    draw_scrubber_arc(
        mesh,
        geom.center,
        geom.opacity,
        snap.opacity_vis / 100.0,
        snap.hover[ControlId::Opacity.idx()],
        dragging == Some(ControlId::Opacity),
        snap.snap,
        10,
        inner_alpha,
        pal,
    );

    // 2. Blur scrubber arc
    draw_scrubber_arc(
        mesh,
        geom.center,
        geom.blur,
        snap.blur_vis / 20.0,
        snap.hover[ControlId::Blur.idx()],
        dragging == Some(ControlId::Blur),
        snap.snap,
        10,
        inner_alpha,
        pal,
    );

    // 3. Blend segmented arc (normal / multiply / screen / difference) + sliding ink pill
    draw_segmented_arc(
        mesh,
        geom.center,
        geom.blend,
        geom.blend_segment_center(snap.blend_vis),
        0.056,
        snap.hover[ControlId::Blend.idx()],
        inner_alpha,
        pal,
    );

    // 4. Snap toggle pill + warm amber indicator dot
    {
        let h = snap.hover[ControlId::Snap.idx()];
        draw_base_capsule(mesh, geom.center, geom.snap, h, false, inner_alpha, pal);
        let dot_a = geom.snap.end + 0.01;
        let dot_p = geom.snap.point_at(geom.center, dot_a, 0.0);
        draw_indicator_dot(mesh, dot_p, snap.snap_t, inner_alpha, pal);
    }

    // 5. Live editable layer name pill (expands smoothly as you type)
    {
        let h = snap.hover[ControlId::Name.idx()];
        draw_base_capsule(
            mesh,
            geom.center,
            geom.name,
            h,
            snap.editing_name,
            inner_alpha,
            pal,
        );
    }

    // 6. Effects expandable toggle pill + rotating chevron + amber indicator when active
    {
        let h = snap.hover[ControlId::Effects.idx()];
        // Keep `effects` pill at full 1.0 crispness even when outer ring is open
        draw_base_capsule(
            mesh,
            geom.center,
            geom.effects,
            h,
            snap.effects_open,
            1.0,
            pal,
        );

        let chev_a = geom.effects.end + 0.025;
        let chev_p = geom.effects.point_at(geom.center, chev_a, 0.0);
        draw_rotating_chevron(mesh, chev_p, snap.effects_t, pal.text_primary);

        let any_outer_active = snap.effects_open
            || snap.tilt_3d
            || snap.tint != TintMode::None
            || (snap.contrast - 100.0).abs() > 0.5;
        let dot_t = if any_outer_active {
            snap.effects_t.max(0.85)
        } else {
            0.0
        };
        if dot_t > 0.01 {
            let dot_p = geom
                .effects
                .point_at(geom.center, geom.effects.start - 0.025, 0.0);
            draw_indicator_dot(mesh, dot_p, dot_t, 1.0, pal);
        }
    }

    // 7. Second concentric outer arc (springs open when `effects` is toggled)
    if snap.effects_t > 0.015 {
        let oa = snap.effects_t;

        // Shadow scrubber arc (0%..100%)
        draw_scrubber_arc(
            mesh,
            geom.center,
            geom.shadow,
            snap.shadow_vis / 100.0,
            snap.hover[ControlId::Shadow.idx()],
            dragging == Some(ControlId::Shadow),
            snap.snap,
            10,
            oa,
            pal,
        );

        // 3D tilt toggle pill + warm amber dot
        {
            let h = snap.hover[ControlId::Tilt3d.idx()];
            draw_base_capsule(mesh, geom.center, geom.tilt_3d, h, false, oa, pal);
            let dot_p = geom
                .tilt_3d
                .point_at(geom.center, geom.tilt_3d.end + 0.015, 0.0);
            draw_indicator_dot(mesh, dot_p, snap.tilt_t, oa, pal);
        }

        // Tint segmented arc (none / warm / mono) + sliding ink pill
        draw_segmented_arc(
            mesh,
            geom.center,
            geom.tint,
            geom.tint_segment_center(snap.tint_vis),
            0.036,
            snap.hover[ControlId::Tint.idx()],
            oa,
            pal,
        );

        // Contrast scrubber arc (100%..180%)
        draw_scrubber_arc(
            mesh,
            geom.center,
            geom.contrast,
            (snap.contrast_vis - 100.0) / 80.0,
            snap.hover[ControlId::Contrast.idx()],
            dragging == Some(ControlId::Contrast),
            snap.snap,
            8,
            oa,
            pal,
        );
    }
}

fn draw_base_capsule(
    mesh: &mut MeshBuilder,
    center: Point,
    span: ArcSpan,
    hover_t: f32,
    focused: bool,
    alpha: f32,
    pal: &Palette,
) {
    let shadow_col = with_alpha(pal.pill_shadow, alpha * (1.0 + 0.35 * hover_t));
    mesh.fill_arc_shadow(center, span, 3.0, 9.0, shadow_col);

    let bg = with_alpha(lerp_color(pal.pill_bg, pal.pill_hover, hover_t), alpha);
    mesh.fill_arc_capsule(center, span, bg, 1.0);

    let border_col = if focused {
        pal.pill_border_focus
    } else {
        lerp_color(pal.pill_border, pal.pill_border_hover, hover_t)
    };
    let border_w = if focused { 1.35 } else { 1.0 };
    mesh.stroke_arc_capsule(center, span, border_w, with_alpha(border_col, alpha), 0.9);
}

#[allow(clippy::too_many_arguments)]
fn draw_scrubber_arc(
    mesh: &mut MeshBuilder,
    center: Point,
    span: ArcSpan,
    frac: f32,
    hover_t: f32,
    active_drag: bool,
    snap_on: bool,
    detent_count: usize,
    alpha: f32,
    pal: &Palette,
) {
    let f = frac.clamp(0.0, 1.0);
    draw_base_capsule(mesh, center, span, hover_t, active_drag, alpha, pal);

    // Subtle detent ticks along the inner track when `snap` is active
    if snap_on && detent_count > 1 {
        let tick_col = with_alpha(pal.detent_tick, alpha);
        for i in 1..detent_count {
            let t = i as f32 / detent_count as f32;
            let a = lerp_f32(span.start, span.end, t);
            let p0 = span.point_at(center, a, -span.half_w + 5.0);
            let p1 = span.point_at(center, a, -span.half_w + 9.0);
            mesh.stroke_segment(p0, p1, 1.0, tick_col, 0.6);
        }
    }

    // Tactile curved filled progress capsule nested inside the outer capsule
    let inset = 4.5;
    let fill_hw = (span.half_w - inset).max(6.0);
    if f > 0.008 {
        let fill_end = lerp_f32(span.start, span.end, f);
        let fill_span = ArcSpan {
            r_mid: span.r_mid,
            half_w: fill_hw,
            start: span.start,
            end: fill_end,
        };
        let fill_col = with_alpha(
            if active_drag {
                pal.fill_track_active
            } else {
                lerp_color(pal.fill_track, pal.fill_track_active, hover_t * 0.5)
            },
            alpha,
        );
        mesh.fill_arc_capsule(center, fill_span, fill_col, 0.9);

        // Crisp machined radial tip line at the active end of the scrubber
        let tip_a = fill_end;
        let tip_h = fill_hw * 0.42;
        let p0 = span.point_at(center, tip_a, -tip_h);
        let p1 = span.point_at(center, tip_a, tip_h);
        let tip_alpha = alpha * if active_drag { 0.85 } else { 0.35 + 0.35 * hover_t };
        mesh.stroke_segment(p0, p1, 1.6, with_alpha(pal.fill_tip, tip_alpha), 0.7);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_segmented_arc(
    mesh: &mut MeshBuilder,
    center: Point,
    span: ArcSpan,
    active_center_angle: f32,
    pill_half_angle: f32,
    hover_t: f32,
    alpha: f32,
    pal: &Palette,
) {
    draw_base_capsule(mesh, center, span, hover_t, false, alpha, pal);

    let active_span = ArcSpan {
        r_mid: span.r_mid,
        half_w: (span.half_w - 4.5).max(8.0),
        start: active_center_angle - pill_half_angle,
        end: active_center_angle + pill_half_angle,
    };
    mesh.fill_arc_capsule(center, active_span, with_alpha(pal.active_pill, alpha), 1.0);
}

fn draw_indicator_dot(
    mesh: &mut MeshBuilder,
    pos: Point,
    active_t: f32,
    alpha: f32,
    pal: &Palette,
) {
    if active_t > 0.02 {
        // Soft warm amber halo + crisp solid vermilion-amber dot (ZERO green, ZERO purple)
        mesh.fill_disc(
            pos.x,
            pos.y,
            6.5 * active_t,
            with_alpha(pal.accent_halo, alpha * active_t),
            2.2,
        );
        mesh.fill_disc(
            pos.x,
            pos.y,
            3.3,
            with_alpha(pal.accent_dot, alpha * active_t),
            0.8,
        );
    }
    if active_t < 0.98 {
        mesh.stroke_circle(
            pos.x,
            pos.y,
            3.3,
            1.1,
            with_alpha(pal.dot_off_ring, alpha * (1.0 - active_t)),
            0.7,
        );
    }
}

fn draw_rotating_chevron(mesh: &mut MeshBuilder, pos: Point, open_t: f32, color: Color) {
    // Rotates smoothly 180 deg from downward `v` to upward `^`
    let rot = open_t * PI;
    let (sr, cr) = rot.sin_cos();
    let rotate = |x: f32, y: f32| Point::new(pos.x + x * cr - y * sr, pos.y + x * sr + y * cr);

    let left = rotate(-3.8, -1.6);
    let mid = rotate(0.0, 2.2);
    let right = rotate(3.8, -1.6);
    mesh.stroke_segment(left, mid, 1.4, color, 0.65);
    mesh.stroke_segment(mid, right, 1.4, color, 0.65);
}

// ============================================================================
// Crisp Typography & Tabular-Nums Readouts Along Curved Arcs
// ============================================================================

fn draw_radial_rings_text(
    renderer: &mut iced::Renderer,
    bounds: Rectangle,
    geom: &DialGeometry,
    snap: &DialSnapshot,
    pal: &Palette,
) {
    let inner_alpha = lerp_f32(1.0, 0.86, snap.effects_t);
    let sans_med = Font {
        weight: iced::font::Weight::Medium,
        ..Font::DEFAULT
    };
    let sans_semi = Font {
        weight: iced::font::Weight::Semibold,
        ..Font::DEFAULT
    };

    // 1. Opacity scrubber labels: `opacity` + live tabular-nums `84%`
    {
        let label_p = geom
            .opacity
            .point_at(geom.center, lerp_f32(geom.opacity.start, geom.opacity.end, 0.14), 0.0);
        draw_centered_text(
            renderer,
            "opacity",
            label_p,
            11.5,
            sans_med,
            with_alpha(pal.text_secondary, inner_alpha),
            bounds,
        );

        let val_p = geom
            .opacity
            .point_at(geom.center, lerp_f32(geom.opacity.start, geom.opacity.end, 0.86), 0.0);
        let pct_str = format!("{}%", snap.opacity_vis.round() as i32);
        draw_tabular_centered_text(
            renderer,
            &pct_str,
            val_p,
            12.0,
            sans_semi,
            with_alpha(pal.text_primary, inner_alpha),
            bounds,
        );
    }

    // 2. Blur scrubber labels: `blur` + live tabular-nums `0.0px`
    {
        let label_p = geom
            .blur
            .point_at(geom.center, lerp_f32(geom.blur.start, geom.blur.end, 0.16), 0.0);
        draw_centered_text(
            renderer,
            "blur",
            label_p,
            11.5,
            sans_med,
            with_alpha(pal.text_secondary, inner_alpha),
            bounds,
        );

        let val_p = geom
            .blur
            .point_at(geom.center, lerp_f32(geom.blur.start, geom.blur.end, 0.84), 0.0);
        let blur_str = format!("{:.1}px", snap.blur_vis);
        draw_tabular_centered_text(
            renderer,
            &blur_str,
            val_p,
            11.5,
            sans_semi,
            with_alpha(pal.text_primary, inner_alpha),
            bounds,
        );
    }

    // 3. Blend segmented arc labels (`normal` / `multiply` / `screen` / `difference`)
    for mode in BlendMode::ALL {
        let idx = mode.index() as f32;
        let a = geom.blend_segment_center(idx);
        let p = geom.blend.point_at(geom.center, a, 0.0);
        let dist = (snap.blend_vis - idx).abs().clamp(0.0, 1.0);
        let active_weight = (1.0 - dist * 1.4).clamp(0.0, 1.0);
        let col = with_alpha(
            lerp_color(pal.text_secondary, pal.active_pill_text, active_weight),
            inner_alpha,
        );
        let size = if mode == BlendMode::Difference {
            10.0
        } else {
            10.5
        };
        draw_centered_text(
            renderer,
            mode.label(),
            p,
            size,
            if active_weight > 0.5 { sans_semi } else { sans_med },
            col,
            bounds,
        );
    }

    // Subtle inner micro-caption for blend
    {
        let cap_p = geom
            .blend
            .point_at(geom.center, geom.blend.mid(), -(HALF_W_INNER + 16.0));
        draw_centered_text(
            renderer,
            "blend",
            cap_p,
            9.5,
            sans_med,
            with_alpha(pal.text_muted, inner_alpha * 0.85),
            bounds,
        );
    }

    // 4. Snap toggle label
    {
        let p = geom
            .snap
            .point_at(geom.center, geom.snap.start - 0.01, 0.0);
        let col = with_alpha(
            lerp_color(pal.text_secondary, pal.text_primary, snap.snap_t),
            inner_alpha,
        );
        draw_centered_text(renderer, "snap", p, 11.5, sans_med, col, bounds);
    }

    // 5. Live editable layer name pill label + active typing caret
    {
        let p = geom.name.point_at(geom.center, geom.name.mid(), 0.0);
        let display = if snap.editing_name {
            format!("{}|", snap.layer_name)
        } else if snap.layer_name.is_empty() {
            String::from("name")
        } else {
            snap.layer_name.clone()
        };
        let col = with_alpha(
            if snap.layer_name.is_empty() && !snap.editing_name {
                pal.text_muted
            } else {
                pal.text_primary
            },
            inner_alpha,
        );
        draw_centered_text(renderer, &display, p, 11.5, sans_semi, col, bounds);

        let cap_p = geom
            .name
            .point_at(geom.center, geom.name.mid(), -(HALF_W_INNER + 14.0));
        draw_centered_text(
            renderer,
            "name",
            cap_p,
            9.5,
            sans_med,
            with_alpha(pal.text_muted, inner_alpha * 0.85),
            bounds,
        );
    }

    // 6. Effects expandable pill label
    {
        let p = geom.effects.point_at(geom.center, geom.effects.mid(), 0.0);
        draw_centered_text(renderer, "effects", p, 11.5, sans_semi, pal.text_primary, bounds);
    }

    // 7. Outer concentric arc labels (fade in cleanly with `effects_t`)
    if snap.effects_t > 0.12 {
        let oa = ((snap.effects_t - 0.12) / 0.88).clamp(0.0, 1.0);

        // Shadow scrubber (`shadow` + `30%`)
        {
            let lp = geom
                .shadow
                .point_at(geom.center, lerp_f32(geom.shadow.start, geom.shadow.end, 0.18), 0.0);
            draw_centered_text(
                renderer,
                "shadow",
                lp,
                11.0,
                sans_med,
                with_alpha(pal.text_secondary, oa),
                bounds,
            );
            let vp = geom
                .shadow
                .point_at(geom.center, lerp_f32(geom.shadow.start, geom.shadow.end, 0.84), 0.0);
            let s = format!("{}%", snap.shadow_vis.round() as i32);
            draw_tabular_centered_text(
                renderer,
                &s,
                vp,
                11.5,
                sans_semi,
                with_alpha(pal.text_primary, oa),
                bounds,
            );
        }

        // 3D tilt toggle label
        {
            let p = geom
                .tilt_3d
                .point_at(geom.center, geom.tilt_3d.mid() - 0.03, 0.0);
            let col = with_alpha(
                lerp_color(pal.text_secondary, pal.text_primary, snap.tilt_t),
                oa,
            );
            draw_centered_text(renderer, "3d tilt", p, 11.0, sans_med, col, bounds);
        }

        // Tint segmented arc (`none` / `warm` / `mono`)
        for mode in TintMode::ALL {
            let idx = mode.index() as f32;
            let a = geom.tint_segment_center(idx);
            let p = geom.tint.point_at(geom.center, a, 0.0);
            let dist = (snap.tint_vis - idx).abs().clamp(0.0, 1.0);
            let active_w = (1.0 - dist * 1.4).clamp(0.0, 1.0);
            let col = with_alpha(
                lerp_color(pal.text_secondary, pal.active_pill_text, active_w),
                oa,
            );
            draw_centered_text(
                renderer,
                mode.label(),
                p,
                10.5,
                if active_w > 0.5 { sans_semi } else { sans_med },
                col,
                bounds,
            );
        }

        // Subtle outer micro-caption for tint
        {
            let cap_p = geom
                .tint
                .point_at(geom.center, geom.tint.mid(), HALF_W_OUTER + 16.0);
            draw_centered_text(
                renderer,
                "tint",
                cap_p,
                9.5,
                sans_med,
                with_alpha(pal.text_muted, oa * 0.85),
                bounds,
            );
        }

        // Contrast scrubber (`contrast` + `100%`)
        {
            let lp = geom
                .contrast
                .point_at(geom.center, lerp_f32(geom.contrast.start, geom.contrast.end, 0.14), 0.0);
            draw_centered_text(
                renderer,
                "contrast",
                lp,
                10.5,
                sans_med,
                with_alpha(pal.text_secondary, oa),
                bounds,
            );
            let vp = geom
                .contrast
                .point_at(geom.center, lerp_f32(geom.contrast.start, geom.contrast.end, 0.88), 0.0);
            let s = format!("{}%", snap.contrast_vis.round() as i32);
            draw_tabular_centered_text(
                renderer,
                &s,
                vp,
                11.5,
                sans_semi,
                with_alpha(pal.text_primary, oa),
                bounds,
            );
        }
    }
}

fn draw_centered_text(
    renderer: &mut iced::Renderer,
    content: &str,
    center: Point,
    size: f32,
    font: Font,
    color: Color,
    clip_bounds: Rectangle,
) {
    if color.a <= 0.005 {
        return;
    }
    renderer.fill_text(
        adv_text::Text {
            content: content.to_string(),
            bounds: Size::new(260.0, size * 1.6),
            size: Pixels(size),
            line_height: adv_text::LineHeight::default(),
            font,
            align_x: adv_text::Alignment::Center,
            align_y: alignment::Vertical::Center,
            shaping: adv_text::Shaping::Basic,
            wrapping: adv_text::Wrapping::None,
        },
        center,
        color,
        clip_bounds,
    );
}

/// Renders numeric readouts (`71%`, `12.0px`, `100%`) with fixed-width tabular digit cells
/// so digits never jitter horizontally while scrubbing at 120 FPS.
fn draw_tabular_centered_text(
    renderer: &mut iced::Renderer,
    content: &str,
    center: Point,
    size: f32,
    font: Font,
    color: Color,
    clip_bounds: Rectangle,
) {
    if color.a <= 0.005 {
        return;
    }
    let digit_w = size * 0.62;
    let dot_w = size * 0.30;
    let pct_w = size * 0.86;
    let px_w = size * 0.56;

    let mut widths: Vec<(char, f32)> = Vec::with_capacity(content.len());
    let mut total_w = 0.0_f32;
    for ch in content.chars() {
        let w = if ch.is_ascii_digit() {
            digit_w
        } else if ch == '.' {
            dot_w
        } else if ch == '%' {
            pct_w
        } else {
            px_w
        };
        widths.push((ch, w));
        total_w += w;
    }

    let mut cursor_x = center.x - total_w * 0.5;
    for (ch, w) in widths {
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        draw_centered_text(
            renderer,
            s,
            Point::new(cursor_x + w * 0.5, center.y),
            size,
            font,
            color,
            clip_bounds,
        );
        cursor_x += w;
    }
}
