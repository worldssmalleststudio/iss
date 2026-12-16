//! Playable interactive ISS WebAssembly utility demos styled with the Studio Surface system:
//! - `util-touch-action`: playable 2D pan, clamped horizontal spring track, and custom vector steering
//! - `util-pointer-events`: frosted overlay shield toggling `pointer-events-none` vs `pointer-events-auto`
//! - `util-user-select`: playable character range drag-selection (`select-text`), single-click (`select-all`), and locked (`select-none`)
//! - `util-resize`: draggable corner-handle resizable panel (`resize`, `resize-x`, `resize-y`, `resize-none`)
//! - `util-scroll-snap-type`: playable horizontal snap rail (`snap-mandatory` vs `snap-proximity`, `snap-start`/`center`/`end`)
//! - `util-transition-property`: live interpolated transitions via `iss::interpolate_styles` (`all`, `colors`, `transform`, `opacity`, `none`)
//! - `util-animation`: continuous Tailwind v4 keyframe engine via `iss::eval_animation_frame` (`spin`, `ping`, `pulse`, `bounce`) with Play/Pause
//! - `util-accent-color`: live clickable checkboxes, radios, and slider tinted across `sky`, `amber`, `rose`, and `ink` with WCAG checkmarks

use iced::mouse::Interaction;
use iced::widget::{button, checkbox, radio, slider, text, Space};
use iss::{
    box_tw, cn, col_tw, compute_snap_target, eval_animation_frame, interpolate_styles, row_tw,
    stack_tw, svg_tw, touch_action_allows_scroll, tw, AnimationPreset, IssLength, IssStyle,
    ScrollSnapAlign, ScrollSnapStrictness, SnapItem, SvgLineCap, SvgLineJoin, SvgScene,
    TouchAction, TwExt,
};

use super::landing::{LandingLook, Spring1D};
use super::utilities::{preset_pills, preset_pills_compact, util_shell};
use super::widgets::{DragPoint, DragSurfaceWidget, PointerStageWidget};
use super::{Msg, UiElement};

fn lucide_scene() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s
}

fn icon_move_2d() -> SvgScene {
    lucide_scene()
        .path("M12 3 v18")
        .path("M3 12 h18")
        .path("M9 6 l3 -3 l3 3")
        .path("M9 18 l3 3 l3 -3")
        .path("M6 9 l-3 3 l3 3")
        .path("M18 9 l3 3 l-3 3")
}

fn icon_move_x() -> SvgScene {
    lucide_scene()
        .path("M4 12 h16")
        .path("M8 8 l-4 4 l4 4")
        .path("M16 8 l4 4 l-4 4")
}

fn icon_shield() -> SvgScene {
    lucide_scene().path("M12 3 L19 6 v5.5 c0 4.6 -3 8.4 -7 9.5 c-4 -1.1 -7 -4.9 -7 -9.5 V6 Z")
}

fn icon_zap() -> SvgScene {
    lucide_scene().path("M13 2 L4 14 h7 l-1 8 L19 10 h-7 Z")
}

fn icon_resize_corner(mode: usize) -> SvgScene {
    match mode {
        // resize (both axes)
        0 => lucide_scene()
            .path("M19 9 v10 H9")
            .path("M19 14 v5 h-5"),
        // resize-x (horizontal)
        1 => lucide_scene()
            .path("M15 7 v10")
            .path("M19 5 v14"),
        // resize-y (vertical)
        2 => lucide_scene()
            .path("M7 15 h10")
            .path("M5 19 h14"),
        // resize-none (locked)
        _ => lucide_scene()
            .path("M8 12 h8 a2 2 0 0 1 2 2 v4 a2 2 0 0 1 -2 2 H8 a2 2 0 0 1 -2 -2 v-4 a2 2 0 0 1 2 -2 Z")
            .path("M9 12 V9 a3 3 0 0 1 6 0 v3"),
    }
}

fn icon_chevron_left() -> SvgScene {
    lucide_scene().path("M15 6 l-6 6 l6 6")
}

fn icon_chevron_right() -> SvgScene {
    lucide_scene().path("M9 6 l6 6 l-6 6")
}

fn icon_sparkles() -> SvgScene {
    lucide_scene()
        .path("M12 3 l2.2 5.8 L20 11 l-5.8 2.2 L12 19 l-2.2 -5.8 L4 11 l5.8 -2.2 Z")
}

fn icon_rotor() -> SvgScene {
    lucide_scene()
        .path("M12 3 a9 9 0 0 1 9 9")
        .path("M12 21 a9 9 0 0 1 -9 -9")
        .path("M12 8 a4 4 0 1 0 0 8 a4 4 0 1 0 0 -8 Z")
}

fn icon_beacon() -> SvgScene {
    lucide_scene()
        .path("M12 9 a3 3 0 1 0 0 6 a3 3 0 1 0 0 -6 Z")
        .path("M6.3 6.3 a8 8 0 0 1 11.4 0")
        .path("M17.7 17.7 a8 8 0 0 1 -11.4 0")
}

fn icon_arrow_down() -> SvgScene {
    lucide_scene()
        .path("M12 5 v14")
        .path("M7 14 l5 5 l5 -5")
}

fn icon_play() -> SvgScene {
    lucide_scene().path("M8 6 l10 6 l-10 6 Z")
}

fn icon_pause() -> SvgScene {
    lucide_scene().path("M8 6 v12").path("M16 6 v12")
}

// ============================================================================
// 1. `util-touch-action`
// ============================================================================

pub struct UtilTouchActionDemo {
    pub active_preset: usize,
    pub auto_x: Spring1D,
    pub auto_y: Spring1D,
    auto_origin: (f32, f32),
    pub pan_x: Spring1D,
    pan_origin_x: f32,
    pub vec_x: Spring1D,
    pub vec_y: Spring1D,
    pub reduced_motion: bool,
    pub look: LandingLook,
}

impl Default for UtilTouchActionDemo {
    fn default() -> Self {
        Self {
            active_preset: 0,
            auto_x: Spring1D::spring_px(14.0),
            auto_y: Spring1D::spring_px(-8.0),
            auto_origin: (14.0, -8.0),
            pan_x: Spring1D::spring_px(0.0),
            pan_origin_x: 0.0,
            vec_x: Spring1D::ease_out_px(22.0),
            vec_y: Spring1D::ease_out_px(-12.0),
            reduced_motion: false,
            look: LandingLook::default(),
        }
    }
}

impl UtilTouchActionDemo {
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    pub fn has_active_motion(&self) -> bool {
        self.auto_x.is_moving()
            || self.auto_y.is_moving()
            || self.pan_x.is_moving()
            || self.vec_x.is_moving()
            || self.vec_y.is_moving()
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        let mut moved = false;
        moved |= self.auto_x.step(dt_ms, self.reduced_motion);
        moved |= self.auto_y.step(dt_ms, self.reduced_motion);
        moved |= self.pan_x.step(dt_ms, self.reduced_motion);
        moved |= self.vec_x.step(dt_ms, self.reduced_motion);
        moved |= self.vec_y.step(dt_ms, self.reduced_motion);
        moved
    }

    pub fn state_mask(&self) -> u32 {
        let ax = (self.auto_x.value.round() as i32 + 128).clamp(0, 255) as u32;
        let px = (self.pan_x.value.round() as i32 + 128).clamp(0, 255) as u32;
        let vx = (self.vec_x.value.round() as i32 + 128).clamp(0, 255) as u32;
        (self.active_preset as u32 & 0x7) | (ax << 4) | (px << 12) | (vx << 20)
    }

    fn steer_vector(&mut self, pt: DragPoint, snap: bool) {
        let cx = pt.bounds.width * 0.5;
        let cy = pt.bounds.height * 0.5;
        let mut rx = pt.local_x - cx;
        let mut ry = pt.local_y - cy;
        let dist = (rx * rx + ry * ry).sqrt();
        let max_r = 34.0;
        if dist > max_r && dist > 0.001 {
            rx = rx / dist * max_r;
            ry = ry / dist * max_r;
        }
        if snap || self.reduced_motion {
            self.vec_x.snap(rx);
            self.vec_y.snap(ry);
        } else {
            self.vec_x.set_target(rx, false);
            self.vec_y.set_target(ry, false);
        }
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::SelectUtilPreset(idx) => {
                let next = idx % 3;
                self.active_preset = next;
                match next {
                    0 => {
                        let target_x = if self.auto_x.target >= 0.0 { -24.0 } else { 24.0 };
                        let target_y = if self.auto_y.target >= 0.0 { -12.0 } else { 12.0 };
                        self.auto_x.set_target(target_x, self.reduced_motion);
                        self.auto_y.set_target(target_y, self.reduced_motion);
                    }
                    1 => {
                        // Impulse horizontal pan track and let it spring smoothly back to 0px
                        if self.reduced_motion {
                            self.pan_x.snap(0.0);
                        } else {
                            self.pan_x.value = 38.0;
                            self.pan_x.target = 0.0;
                            self.pan_x.velocity = 0.0;
                        }
                    }
                    _ => {
                        let target_vx = if self.vec_x.target >= 0.0 { -26.0 } else { 26.0 };
                        self.vec_x.set_target(target_vx, self.reduced_motion);
                        self.vec_y.set_target(-14.0, self.reduced_motion);
                    }
                }
            }
            Msg::TouchActionPress(slot, pt) => {
                self.active_preset = slot % 3;
                match slot {
                    0 => {
                        self.auto_origin = (self.auto_x.value, self.auto_y.value);
                    }
                    1 => {
                        self.pan_origin_x = self.pan_x.value;
                    }
                    _ => {
                        self.steer_vector(pt, false);
                    }
                }
            }
            Msg::TouchActionDrag(slot, pt) => match slot {
                0 => {
                    if touch_action_allows_scroll(TouchAction::AUTO, pt.dx, pt.dy) {
                        let nx = (self.auto_origin.0 + pt.dx).clamp(-56.0, 56.0);
                        let ny = (self.auto_origin.1 + pt.dy).clamp(-22.0, 22.0);
                        self.auto_x.snap(nx);
                        self.auto_y.snap(ny);
                    }
                }
                1 => {
                    // `touch-pan-x` permits horizontal scroll and clamps vertical axis
                    if touch_action_allows_scroll(TouchAction::PAN_X, pt.dx.max(1.0), 0.0) {
                        let nx = (self.pan_origin_x + pt.dx).clamp(-56.0, 56.0);
                        self.pan_x.snap(nx);
                    }
                }
                _ => {
                    // `touch-none` blocks browser panning so app handles custom gesture vector
                    if !touch_action_allows_scroll(TouchAction::NONE, pt.dx, pt.dy) {
                        self.steer_vector(pt, false);
                    }
                }
            },
            Msg::TouchActionRelease(1, _) => {
                self.pan_x.set_target(0.0, self.reduced_motion);
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let card_frame = |idx: usize| {
            if self.active_preset == idx {
                tw!("flex-1 h-full p-2.5 gap-1.5 rounded-xl bg-(--color-card) border border-(--color-accent)/45 shadow-sm")
            } else {
                tw!("flex-1 h-full p-2.5 gap-1.5 rounded-xl bg-(--color-card) border border-(--color-line)/12 shadow-xs")
            }
        };

        // Surface 0: touch-auto (2D free pan)
        let ax = (self.auto_x.value * 10.0).round() / 10.0;
        let ay = (self.auto_y.value * 10.0).round() / 10.0;
        let puck_auto_style: IssStyle = cn![
            tw!("w-8 h-8 rounded-full bg-(--color-accent) shadow-md flex items-center justify-center"),
            IssStyle::new().translate_x_px(ax).translate_y_px(ay),
        ];
        let arena_auto = DragSurfaceWidget::new(
            stack_tw(
                [
                    box_tw(
                        Space::new(),
                        tw!("absolute inset-0 bg-(--color-surface) rounded-lg border border-(--color-line)/8"),
                    ),
                    box_tw(
                        box_tw(Space::new(), tw!("w-full h-px bg-(--color-line)/10")),
                        tw!("absolute inset-0 flex items-center justify-center"),
                    ),
                    box_tw(
                        box_tw(Space::new(), tw!("w-px h-full bg-(--color-line)/10")),
                        tw!("absolute inset-0 flex items-center justify-center"),
                    ),
                    box_tw(
                        box_tw(
                            svg_tw(
                                icon_move_2d(),
                                tw!("w-4 h-4 fill-none stroke-(--color-on-accent) stroke-[1.9]"),
                            ),
                            puck_auto_style,
                        ),
                        tw!("absolute inset-0 flex items-center justify-center"),
                    ),
                ],
                tw!("w-full flex-1 rounded-lg overflow-hidden touch-auto"),
            ),
            Interaction::Grab,
            Interaction::Grabbing,
        )
        .on_press(|pt| Msg::TouchActionPress(0, pt))
        .on_drag(|pt| Msg::TouchActionDrag(0, pt))
        .on_release(|pt| Msg::TouchActionRelease(0, pt));

        let card_auto = col_tw(
            [
                row_tw(
                    [
                        text("touch-auto")
                            .tw(tw!("text-[11.5px] font-semibold text-(--color-ink)")),
                        box_tw(
                            text(format!("{:+.0}, {:+.0}", ax, ay)).tw(tw!(
                                "text-[10.5px] font-semibold text-(--color-accent-hi) tabular-nums"
                            )),
                            tw!("px-2 py-0.5 rounded-full bg-(--color-subtle)"),
                        ),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
                arena_auto.into(),
                text("Drag 2D freely").tw(tw!("text-[10.5px] font-medium text-(--color-mono)")),
            ],
            card_frame(0),
        );

        // Surface 1: touch-pan-x (clamped horizontal track with spring return)
        let px = (self.pan_x.value * 10.0).round() / 10.0;
        let puck_pan_style: IssStyle = cn![
            tw!("w-10 h-7 rounded-full bg-(--color-accent) shadow-md flex items-center justify-center"),
            IssStyle::new().translate_x_px(px),
        ];
        let arena_pan_x = DragSurfaceWidget::new(
            stack_tw(
                [
                    box_tw(
                        Space::new(),
                        tw!("absolute inset-0 bg-(--color-surface) rounded-lg border border-(--color-line)/8"),
                    ),
                    box_tw(
                        box_tw(
                            Space::new(),
                            tw!("w-[144px] h-2 rounded-full bg-(--color-line)/10"),
                        ),
                        tw!("absolute inset-0 flex items-center justify-center"),
                    ),
                    box_tw(
                        box_tw(
                            svg_tw(
                                icon_move_x(),
                                tw!("w-4 h-4 fill-none stroke-(--color-on-accent) stroke-[1.9]"),
                            ),
                            puck_pan_style,
                        ),
                        tw!("absolute inset-0 flex items-center justify-center"),
                    ),
                ],
                tw!("w-full flex-1 rounded-lg overflow-hidden touch-pan-x"),
            ),
            Interaction::Grab,
            Interaction::Grabbing,
        )
        .on_press(|pt| Msg::TouchActionPress(1, pt))
        .on_drag(|pt| Msg::TouchActionDrag(1, pt))
        .on_release(|pt| Msg::TouchActionRelease(1, pt));

        let card_pan_x = col_tw(
            [
                row_tw(
                    [
                        text("touch-pan-x")
                            .tw(tw!("text-[11.5px] font-semibold text-(--color-ink)")),
                        box_tw(
                            text(format!("X {:+.0}px", px)).tw(tw!(
                                "text-[10.5px] font-semibold text-(--color-accent-hi) tabular-nums"
                            )),
                            tw!("px-2 py-0.5 rounded-full bg-(--color-subtle)"),
                        ),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
                arena_pan_x.into(),
                text("Clamped X + spring").tw(tw!("text-[10.5px] font-medium text-(--color-mono)")),
            ],
            card_frame(1),
        );

        // Surface 2: touch-none (panning locked, custom gesture vector steered by drag)
        let vx = (self.vec_x.value * 10.0).round() / 10.0;
        let vy = (self.vec_y.value * 10.0).round() / 10.0;
        let tx = (84.0 + vx).clamp(16.0, 152.0);
        let ty = (38.0 + vy).clamp(10.0, 66.0);
        let mut vec_scene = SvgScene::new(168.0, 76.0);
        vec_scene.line_cap = SvgLineCap::Round;
        vec_scene.line_join = SvgLineJoin::Round;
        let vec_scene = vec_scene
            .path("M84 34 a4 4 0 1 0 0 8 a4 4 0 1 0 0 -8 Z")
            .path(format!("M84 38 L{tx:.1} {ty:.1}"))
            .path(format!(
                "M{tx:.1} {:.1} a5 5 0 1 0 0 10 a5 5 0 1 0 0 -10 Z",
                ty - 5.0
            ));

        let arena_none = DragSurfaceWidget::new(
            stack_tw(
                [
                    box_tw(
                        Space::new(),
                        tw!("absolute inset-0 bg-(--color-surface) rounded-lg border border-dashed border-(--color-warm)/40"),
                    ),
                    box_tw(
                        svg_tw(
                            vec_scene,
                            tw!("w-[168px] h-[76px] fill-none stroke-(--color-warm) stroke-[2]"),
                        ),
                        tw!("absolute inset-0 flex items-center justify-center"),
                    ),
                ],
                tw!("w-full flex-1 rounded-lg overflow-hidden touch-none"),
            ),
            Interaction::Crosshair,
            Interaction::Crosshair,
        )
        .on_press(|pt| Msg::TouchActionPress(2, pt))
        .on_drag(|pt| Msg::TouchActionDrag(2, pt))
        .on_release(|pt| Msg::TouchActionRelease(2, pt));

        let mag = (vx * vx + vy * vy).sqrt().round();
        let card_none = col_tw(
            [
                row_tw(
                    [
                        text("touch-none")
                            .tw(tw!("text-[11.5px] font-semibold text-(--color-ink)")),
                        box_tw(
                            text(format!("{mag:.0}px vec")).tw(tw!(
                                "text-[10.5px] font-semibold text-(--color-warm) tabular-nums"
                            )),
                            tw!("px-2 py-0.5 rounded-full bg-(--color-warm)/12"),
                        ),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
                arena_none.into(),
                text("Pan locked / custom vector")
                    .tw(tw!("text-[10.5px] font-medium text-(--color-mono)")),
            ],
            card_frame(2),
        );

        let stage = box_tw(
            row_tw(
                [card_auto, card_pan_x, card_none],
                tw!("w-full h-full p-2.5 gap-2.5 items-stretch"),
            ),
            tw!("w-full h-full bg-(--color-surface) rounded-xl"),
        );

        util_shell(
            self.look,
            stage,
            preset_pills(
                &["touch-auto", "touch-pan-x", "touch-none"],
                self.active_preset,
            ),
        )
    }
}

// ============================================================================
// 2. `util-pointer-events`
// ============================================================================

pub struct UtilPointerEventsDemo {
    pub shield_blocks: bool,
    pub clicks: u32,
    pub blocked: u32,
    pub btn_scale: Spring1D,
    pub block_ring: Spring1D,
    pub reduced_motion: bool,
    pub look: LandingLook,
}

impl Default for UtilPointerEventsDemo {
    fn default() -> Self {
        Self {
            shield_blocks: false,
            clicks: 0,
            blocked: 0,
            btn_scale: Spring1D::spring_unit(1.0),
            block_ring: Spring1D::ease_out_unit(0.0),
            reduced_motion: false,
            look: LandingLook::default(),
        }
    }
}

impl UtilPointerEventsDemo {
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    pub fn has_active_motion(&self) -> bool {
        self.btn_scale.is_moving() || self.block_ring.is_moving()
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        let mut moved = false;
        moved |= self.btn_scale.step(dt_ms, self.reduced_motion);
        moved |= self.block_ring.step(dt_ms, self.reduced_motion);
        moved
    }

    pub fn state_mask(&self) -> u32 {
        u32::from(self.shield_blocks)
            | ((self.clicks & 0xff) << 4)
            | ((self.blocked & 0xff) << 12)
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::SelectUtilPreset(idx) => {
                self.shield_blocks = (idx % 2) == 1;
            }
            Msg::PointerEventsUnderlyingClick => {
                self.clicks = self.clicks.saturating_add(1);
                if !self.reduced_motion {
                    self.btn_scale.value = 1.07;
                    self.btn_scale.target = 1.0;
                    self.btn_scale.velocity = 0.0;
                }
            }
            Msg::PointerEventsShieldBlocked => {
                self.blocked = self.blocked.saturating_add(1);
                if !self.reduced_motion {
                    self.block_ring.value = 1.0;
                    self.block_ring.target = 0.0;
                    self.block_ring.velocity = 0.0;
                }
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let s = self.btn_scale.value.clamp(0.92, 1.12);
        let mut btn_dyn = IssStyle::new();
        if (s - 1.0).abs() > 0.002 {
            btn_dyn = btn_dyn.scale_factor(s);
        }
        let btn_style: IssStyle = cn![
            tw!("px-4 py-2.5 gap-2 rounded-xl bg-(--color-accent) hover:opacity-92 shadow-md items-center cursor-pointer"),
            btn_dyn,
        ];

        let underlying_btn = button(row_tw(
            [
                svg_tw(
                    icon_zap(),
                    tw!("w-4 h-4 fill-none stroke-(--color-on-accent) stroke-[1.9]"),
                ),
                text(format!("Trigger Action ({})", self.clicks)).tw(tw!(
                    "text-[12.5px] font-semibold text-(--color-on-accent) tabular-nums"
                )),
            ],
            tw!("gap-2 items-center"),
        ))
        .on_press(Msg::PointerEventsUnderlyingClick)
        .tw(btn_style);

        let shield_header = row_tw(
            [
                row_tw(
                    [
                        svg_tw(
                            icon_shield(),
                            if self.shield_blocks {
                                tw!("w-3.5 h-3.5 fill-none stroke-(--color-warm) stroke-[1.9]")
                            } else {
                                tw!("w-3.5 h-3.5 fill-none stroke-(--color-accent-hi) stroke-[1.9]")
                            },
                        ),
                        text("Frosted Overlay Shield")
                            .tw(tw!("text-[11px] font-semibold text-(--color-ink)")),
                    ],
                    tw!("gap-1.5 items-center"),
                ),
                box_tw(
                    text(if self.shield_blocks {
                        "intercepting"
                    } else {
                        "pass-through"
                    })
                    .tw(if self.shield_blocks {
                        tw!("text-[10px] font-semibold text-(--color-warm)")
                    } else {
                        tw!("text-[10px] font-semibold text-(--color-accent-hi)")
                    }),
                    if self.shield_blocks {
                        tw!("px-2 py-0.5 rounded-full bg-(--color-warm)/14 border border-(--color-warm)/35")
                    } else {
                        tw!("px-2 py-0.5 rounded-full bg-(--color-accent)/12 border border-(--color-accent)/28")
                    },
                ),
            ],
            tw!("w-full items-center justify-between"),
        );

        let shield_layer: UiElement<'_> = if self.shield_blocks {
            let ring_alpha = self.block_ring.value.clamp(0.0, 1.0);
            let shield_cls = if ring_alpha > 0.12 {
                tw!("w-[308px] h-[108px] p-2.5 rounded-xl bg-(--color-card)/68 backdrop-blur-xs border-2 border-amber-500 shadow-md flex flex-col justify-between pointer-events-auto")
            } else {
                tw!("w-[308px] h-[108px] p-2.5 rounded-xl bg-(--color-card)/62 backdrop-blur-xs border border-(--color-warm)/45 shadow-sm flex flex-col justify-between pointer-events-auto")
            };
            let shield_box = box_tw(
                col_tw(
                    [
                        shield_header,
                        text("Click shield: hit blocked before reaching button")
                            .tw(tw!("text-[10.5px] font-medium text-(--color-ink-2)")),
                    ],
                    tw!("w-full h-full justify-between"),
                ),
                shield_cls,
            );
            DragSurfaceWidget::new(shield_box, Interaction::NotAllowed, Interaction::NotAllowed)
                .on_press(|_| Msg::PointerEventsShieldBlocked)
                .into()
        } else {
            // Genuine ISS `pointer-events-none`: mouse hover and clicks pass straight through
            // this translucent overlay to the real Iced button underneath.
            box_tw(
                shield_header,
                tw!("w-[308px] h-[108px] p-2.5 rounded-xl bg-(--color-card)/22 border border-dashed border-(--color-accent)/45 flex items-start pointer-events-none"),
            )
        };

        let layered_arena = stack_tw(
            [
                box_tw(
                    Space::new(),
                    tw!("absolute inset-0 bg-(--color-card) rounded-xl border border-(--color-line)/10"),
                ),
                box_tw(
                    underlying_btn,
                    tw!("absolute inset-0 pt-4 flex items-center justify-center"),
                ),
                box_tw(
                    shield_layer,
                    tw!("absolute inset-0 flex items-center justify-center"),
                ),
            ],
            tw!("w-[348px] h-[126px] rounded-xl overflow-hidden"),
        );

        let stats_card = col_tw(
            [
                row_tw(
                    [
                        text("Button hits").tw(tw!("text-[11.5px] font-medium text-(--color-ink-2)")),
                        box_tw(
                            text(format!("{}", self.clicks)).tw(tw!(
                                "text-[11.5px] font-semibold text-(--color-accent-hi) tabular-nums"
                            )),
                            tw!("px-2.5 py-0.5 rounded-full bg-(--color-accent)/12"),
                        ),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
                row_tw(
                    [
                        text("Shield blocked")
                            .tw(tw!("text-[11.5px] font-medium text-(--color-ink-2)")),
                        box_tw(
                            text(format!("{}", self.blocked)).tw(tw!(
                                "text-[11.5px] font-semibold text-(--color-warm) tabular-nums"
                            )),
                            tw!("px-2.5 py-0.5 rounded-full bg-(--color-warm)/14"),
                        ),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
                text(if self.shield_blocks {
                    "Overlay captures pointer events"
                } else {
                    "Clicks pass through to button"
                })
                .tw(tw!("text-[10.5px] font-medium text-(--color-mono)")),
            ],
            tw!("w-[216px] h-[126px] p-3.5 justify-between rounded-xl bg-(--color-card) border border-(--color-line)/10 shadow-xs"),
        );

        let stage = box_tw(
            row_tw(
                [layered_arena, stats_card],
                tw!("gap-3.5 items-center justify-center"),
            ),
            tw!("w-full h-full bg-(--color-surface) rounded-xl flex items-center justify-center"),
        );

        util_shell(
            self.look,
            stage,
            preset_pills(
                &["pointer-events-none", "pointer-events-auto"],
                usize::from(self.shield_blocks),
            ),
        )
    }
}

// ============================================================================
// 3. `util-user-select`
// ============================================================================

const SELECT_TEXT_SAMPLE: &str = "Compile Tailwind utilities in Rust";
const SELECT_ALL_TOKEN: &str = "iss-v0.3.0-simd128-preview";

pub struct UtilUserSelectDemo {
    pub active_mode: usize,
    anchor_char: usize,
    pub text_range: (usize, usize),
    pub token_all_selected: bool,
    pub none_attempts: u32,
    pub look: LandingLook,
}

impl Default for UtilUserSelectDemo {
    fn default() -> Self {
        Self {
            active_mode: 1,
            anchor_char: 8,
            text_range: (8, 16), // "Tailwind"
            token_all_selected: false,
            none_attempts: 0,
            look: LandingLook::default(),
        }
    }
}

impl UtilUserSelectDemo {
    pub fn state_mask(&self) -> u32 {
        (self.active_mode as u32 & 0x3)
            | (u32::from(self.token_all_selected) << 3)
            | ((self.text_range.0 as u32 & 0xff) << 4)
            | ((self.text_range.1 as u32 & 0xff) << 12)
            | ((self.none_attempts & 0xff) << 20)
    }

    fn norm_to_char_idx(norm_x: f32) -> usize {
        let len = SELECT_TEXT_SAMPLE.len();
        ((norm_x * (len as f32)).round() as usize).min(len)
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::SelectUtilPreset(idx) => {
                let mode = idx % 3;
                self.active_mode = mode;
                match mode {
                    0 => {
                        self.none_attempts = self.none_attempts.saturating_add(1);
                    }
                    1 => {
                        self.text_range = if self.text_range == (8, 16) {
                            (17, 26) // "utilities"
                        } else {
                            (8, 16) // "Tailwind"
                        };
                    }
                    _ => {
                        self.token_all_selected = true;
                    }
                }
            }
            Msg::UserSelectNonePress => {
                self.active_mode = 0;
                self.none_attempts = self.none_attempts.saturating_add(1);
            }
            Msg::UserSelectTextPress(pt) => {
                self.active_mode = 1;
                let idx = Self::norm_to_char_idx(pt.norm_x);
                self.anchor_char = idx;
                let end = (idx + 1).min(SELECT_TEXT_SAMPLE.len());
                self.text_range = (idx.min(end.saturating_sub(1)), end);
            }
            Msg::UserSelectTextDrag(pt) => {
                self.active_mode = 1;
                let cur = Self::norm_to_char_idx(pt.norm_x);
                let (mut a, mut b) = if cur >= self.anchor_char {
                    (self.anchor_char, cur)
                } else {
                    (cur, self.anchor_char)
                };
                if a == b {
                    b = (a + 1).min(SELECT_TEXT_SAMPLE.len());
                    a = b.saturating_sub(1);
                }
                self.text_range = (a, b);
            }
            Msg::UserSelectAllToggle => {
                self.active_mode = 2;
                self.token_all_selected = !self.token_all_selected;
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let row_cls = |idx: usize| {
            if self.active_mode == idx {
                tw!("w-[576px] h-[40px] px-3 gap-3 rounded-xl bg-(--color-card) border border-(--color-accent)/45 shadow-xs items-center justify-between")
            } else {
                tw!("w-[576px] h-[40px] px-3 gap-3 rounded-xl bg-(--color-card) border border-(--color-line)/10 items-center justify-between")
            }
        };

        // Row 0: select-none
        let none_note = if self.none_attempts == 0 {
            String::from("0 chars / locked")
        } else {
            format!("0 chars / locked ({})", self.none_attempts)
        };
        let row_none = DragSurfaceWidget::new(
            row_tw(
                [
                    box_tw(
                        text("select-none")
                            .tw(tw!("text-[11px] font-semibold text-(--color-mono)")),
                        tw!("w-[88px] py-1 rounded-full bg-(--color-subtle) flex items-center justify-center"),
                    ),
                    box_tw(
                        text("Studio Toolbar Chrome Label")
                            .tw(tw!("text-[12.5px] font-medium text-(--color-ink-2) select-none")),
                        tw!("flex-1"),
                    ),
                    text(none_note)
                        .tw(tw!("text-[11px] font-medium text-(--color-mono) tabular-nums")),
                ],
                row_cls(0),
            ),
            Interaction::NotAllowed,
            Interaction::NotAllowed,
        )
        .on_press(|_| Msg::UserSelectNonePress);

        // Row 1: select-text (drag to highlight range)
        let len = SELECT_TEXT_SAMPLE.len();
        let start = self.text_range.0.min(len);
        let end = self.text_range.1.clamp(start, len);
        let prefix = &SELECT_TEXT_SAMPLE[..start];
        let mid = &SELECT_TEXT_SAMPLE[start..end];
        let suffix = &SELECT_TEXT_SAMPLE[end..];

        let mut spans: Vec<UiElement<'_>> = Vec::with_capacity(3);
        if !prefix.is_empty() {
            spans.push(text(prefix).tw(tw!("text-[12.5px] font-medium text-(--color-ink)")));
        }
        if !mid.is_empty() {
            spans.push(box_tw(
                text(mid).tw(tw!("text-[12.5px] font-semibold text-(--color-on-accent)")),
                tw!("px-1 py-0.5 rounded-xs bg-(--color-accent)"),
            ));
        }
        if !suffix.is_empty() {
            spans.push(text(suffix).tw(tw!("text-[12.5px] font-medium text-(--color-ink)")));
        }

        let text_track = DragSurfaceWidget::new(
            box_tw(
                row_tw(spans, tw!("items-center select-text")),
                tw!("flex-1 h-full flex items-center"),
            ),
            Interaction::Text,
            Interaction::Text,
        )
        .on_press(Msg::UserSelectTextPress)
        .on_drag(Msg::UserSelectTextDrag);

        let sel_count = end.saturating_sub(start);
        let row_text = row_tw(
            [
                box_tw(
                    text("select-text")
                        .tw(tw!("text-[11px] font-semibold text-(--color-accent-hi)")),
                    tw!("w-[88px] py-1 rounded-full bg-(--color-accent)/12 flex items-center justify-center"),
                ),
                text_track.into(),
                text(format!("{sel_count} chars [{start}..{end}]")).tw(tw!(
                    "text-[11px] font-semibold text-(--color-accent-hi) tabular-nums"
                )),
            ],
            row_cls(1),
        );

        // Row 2: select-all (single click selects full token)
        let tok_len = SELECT_ALL_TOKEN.len();
        let token_view = if self.token_all_selected {
            box_tw(
                text(SELECT_ALL_TOKEN)
                    .tw(tw!("text-[12.5px] font-semibold text-(--color-on-accent) select-all")),
                tw!("px-2 py-0.5 rounded-md bg-(--color-accent)"),
            )
        } else {
            box_tw(
                text(SELECT_ALL_TOKEN)
                    .tw(tw!("text-[12.5px] font-medium text-(--color-ink) select-all")),
                tw!("px-2 py-0.5 rounded-md bg-(--color-subtle)"),
            )
        };
        let all_readout = if self.token_all_selected {
            format!("All {tok_len} chars")
        } else {
            String::from("Click selects all")
        };
        let row_all = DragSurfaceWidget::new(
            row_tw(
                [
                    box_tw(
                        text("select-all")
                            .tw(tw!("text-[11px] font-semibold text-(--color-warm)")),
                        tw!("w-[88px] py-1 rounded-full bg-(--color-warm)/14 flex items-center justify-center"),
                    ),
                    box_tw(token_view, tw!("flex-1 flex items-center")),
                    text(all_readout)
                        .tw(tw!("text-[11px] font-semibold text-(--color-warm) tabular-nums")),
                ],
                row_cls(2),
            ),
            Interaction::Pointer,
            Interaction::Pointer,
        )
        .on_press(|_| Msg::UserSelectAllToggle);

        let stage = box_tw(
            col_tw(
                [row_none.into(), row_text, row_all.into()],
                tw!("gap-2 items-center justify-center"),
            ),
            tw!("w-full h-full bg-(--color-surface) rounded-xl flex items-center justify-center"),
        );

        util_shell(
            self.look,
            stage,
            preset_pills(
                &["select-none", "select-text", "select-all"],
                self.active_mode,
            ),
        )
    }
}

// ============================================================================
// 4. `util-resize`
// ============================================================================

const RESIZE_MIN_W: f32 = 184.0;
const RESIZE_MAX_W: f32 = 388.0;
const RESIZE_MIN_H: f32 = 68.0;
const RESIZE_MAX_H: f32 = 124.0;
const RESIZE_DEF_W: f32 = 272.0;
const RESIZE_DEF_H: f32 = 96.0;

pub struct UtilResizeDemo {
    pub mode: usize,
    pub width_px: f32,
    pub height_px: f32,
    start_size: (f32, f32),
    pub look: LandingLook,
}

impl Default for UtilResizeDemo {
    fn default() -> Self {
        Self {
            mode: 0,
            width_px: RESIZE_DEF_W,
            height_px: RESIZE_DEF_H,
            start_size: (RESIZE_DEF_W, RESIZE_DEF_H),
            look: LandingLook::default(),
        }
    }
}

impl UtilResizeDemo {
    pub fn state_mask(&self) -> u32 {
        (self.mode as u32 & 0x3)
            | ((self.width_px.round() as u32 & 0x3ff) << 4)
            | ((self.height_px.round() as u32 & 0x3ff) << 14)
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::SelectUtilPreset(idx) => {
                self.mode = idx % 4;
            }
            Msg::ResizePress(_) => {
                self.start_size = (self.width_px, self.height_px);
            }
            Msg::ResizeDrag(pt) => match self.mode {
                0 => {
                    self.width_px = (self.start_size.0 + pt.dx).clamp(RESIZE_MIN_W, RESIZE_MAX_W);
                    self.height_px = (self.start_size.1 + pt.dy).clamp(RESIZE_MIN_H, RESIZE_MAX_H);
                }
                1 => {
                    self.width_px = (self.start_size.0 + pt.dx).clamp(RESIZE_MIN_W, RESIZE_MAX_W);
                }
                2 => {
                    self.height_px = (self.start_size.1 + pt.dy).clamp(RESIZE_MIN_H, RESIZE_MAX_H);
                }
                _ => {}
            },
            Msg::ResizeRelease => {}
            Msg::ResizeReset => {
                self.width_px = RESIZE_DEF_W;
                self.height_px = RESIZE_DEF_H;
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let (mode_label, axis_note, grip_cursor, resize_tw) = match self.mode {
            0 => (
                "resize",
                "Both X and Y axes active",
                Interaction::ResizingDiagonallyDown,
                tw!("resize"),
            ),
            1 => (
                "resize-x",
                "Horizontal width only",
                Interaction::ResizingHorizontally,
                tw!("resize-x"),
            ),
            2 => (
                "resize-y",
                "Vertical height only",
                Interaction::ResizingVertically,
                tw!("resize-y"),
            ),
            _ => (
                "resize-none",
                "Dimensions locked",
                Interaction::NotAllowed,
                tw!("resize-none"),
            ),
        };

        let grip_btn = DragSurfaceWidget::new(
            box_tw(
                svg_tw(
                    icon_resize_corner(self.mode),
                    if self.mode == 3 {
                        tw!("w-4 h-4 fill-none stroke-(--color-mono) stroke-[1.9]")
                    } else {
                        tw!("w-4 h-4 fill-none stroke-(--color-on-accent) stroke-[2]")
                    },
                ),
                if self.mode == 3 {
                    tw!("w-8 h-8 rounded-tl-xl rounded-br-xl bg-(--color-subtle) border-t border-l border-(--color-line)/12 flex items-center justify-center")
                } else {
                    tw!("w-8 h-8 rounded-tl-xl rounded-br-xl bg-(--color-accent) shadow-xs flex items-center justify-center")
                },
            ),
            grip_cursor,
            grip_cursor,
        )
        .on_press(Msg::ResizePress)
        .on_drag(Msg::ResizeDrag)
        .on_release(|_| Msg::ResizeRelease);

        let panel_style: IssStyle = cn![
            tw!("rounded-xl bg-(--color-card) border border-(--color-accent)/45 shadow-md overflow-hidden"),
            resize_tw,
            IssStyle::new()
                .w_px(self.width_px.round())
                .h_px(self.height_px.round()),
        ];

        let resizable_panel = stack_tw(
            [
                box_tw(
                    col_tw(
                        [
                            row_tw(
                                [
                                    text("Resizable Surface").tw(tw!(
                                        "text-[12.5px] font-semibold text-(--color-ink)"
                                    )),
                                    box_tw(
                                        text(mode_label).tw(tw!(
                                            "text-[10.5px] font-semibold text-(--color-accent-hi)"
                                        )),
                                        tw!("px-2 py-0.5 rounded-full bg-(--color-accent)/12"),
                                    ),
                                ],
                                tw!("gap-2 items-center"),
                            ),
                            text(axis_note)
                                .tw(tw!("text-[11px] font-medium text-(--color-mono)")),
                        ],
                        tw!("p-3 gap-0.5"),
                    ),
                    tw!("absolute inset-0"),
                ),
                box_tw(
                    grip_btn,
                    tw!("absolute bottom-0 right-0"),
                ),
            ],
            panel_style,
        );

        let blueprint_arena = box_tw(
            resizable_panel,
            tw!("w-[408px] h-[140px] p-2 rounded-xl bg-(--color-card)/45 border border-dashed border-(--color-line)/16 flex items-start justify-start"),
        );

        let w_pct = ((self.width_px - RESIZE_MIN_W) / (RESIZE_MAX_W - RESIZE_MIN_W) * 100.0)
            .clamp(8.0, 100.0);
        let h_pct = ((self.height_px - RESIZE_MIN_H) / (RESIZE_MAX_H - RESIZE_MIN_H) * 100.0)
            .clamp(8.0, 100.0);
        let x_active = self.mode == 0 || self.mode == 1;
        let y_active = self.mode == 0 || self.mode == 2;

        let inspector = col_tw(
            [
                col_tw(
                    [
                        text("Dimensions")
                            .tw(tw!("text-[10.5px] font-medium text-(--color-mono)")),
                        text(format!(
                            "{:.0} x {:.0} px",
                            self.width_px.round(),
                            self.height_px.round()
                        ))
                        .tw(tw!(
                            "text-[14px] font-semibold text-(--color-ink) tabular-nums"
                        )),
                    ],
                    tw!("gap-0.5"),
                ),
                col_tw(
                    [
                        box_tw(
                            box_tw(
                                Space::new(),
                                cn![
                                    if x_active {
                                        tw!("h-full rounded-full bg-(--color-accent)")
                                    } else {
                                        tw!("h-full rounded-full bg-(--color-mono)/35")
                                    },
                                    IssStyle::new().w_len(IssLength::Percent(w_pct)),
                                ],
                            ),
                            tw!("w-full h-1.5 rounded-full bg-(--color-subtle) overflow-hidden"),
                        ),
                        box_tw(
                            box_tw(
                                Space::new(),
                                cn![
                                    if y_active {
                                        tw!("h-full rounded-full bg-(--color-warm)")
                                    } else {
                                        tw!("h-full rounded-full bg-(--color-mono)/35")
                                    },
                                    IssStyle::new().w_len(IssLength::Percent(h_pct)),
                                ],
                            ),
                            tw!("w-full h-1.5 rounded-full bg-(--color-subtle) overflow-hidden"),
                        ),
                    ],
                    tw!("w-full gap-1.5"),
                ),
                button(
                    text("Reset size")
                        .tw(tw!("text-[11px] font-semibold text-(--color-ink-2)")),
                )
                .on_press(Msg::ResizeReset)
                .tw(tw!(
                    "w-full py-1.5 rounded-lg bg-(--color-subtle) hover:bg-(--color-surface) border border-(--color-line)/10 flex items-center justify-center cursor-pointer"
                )),
            ],
            tw!("w-[172px] h-[140px] p-3 justify-between rounded-xl bg-(--color-card) border border-(--color-line)/10 shadow-xs"),
        );

        let stage = box_tw(
            row_tw(
                [blueprint_arena, inspector],
                tw!("gap-3 items-center justify-center"),
            ),
            tw!("w-full h-full bg-(--color-surface) rounded-xl flex items-center justify-center"),
        );

        util_shell(
            self.look,
            stage,
            preset_pills(
                &["resize", "resize-x", "resize-y", "resize-none"],
                self.mode,
            ),
        )
    }
}

// ============================================================================
// 5. `util-scroll-snap-type`
// ============================================================================

const SNAP_VIEWPORT_W: f32 = 592.0;
const SNAP_CARD_W: f32 = 172.0;
const SNAP_GAP: f32 = 14.0;
const SNAP_STRIDE: f32 = SNAP_CARD_W + SNAP_GAP;
const SNAP_TRACK_PAD: f32 = 114.0;
const SNAP_SCROLL_PAD: f32 = 24.0;
const SNAP_CARD_COUNT: usize = 5;
const SNAP_CONTENT_W: f32 =
    SNAP_TRACK_PAD * 2.0 + (SNAP_CARD_COUNT as f32) * SNAP_CARD_W + 4.0 * SNAP_GAP;
const SNAP_MAX_OFFSET: f32 = SNAP_CONTENT_W - SNAP_VIEWPORT_W;

pub struct UtilScrollSnapTypeDemo {
    pub strictness: ScrollSnapStrictness,
    pub align: ScrollSnapAlign,
    pub scroll_x: Spring1D,
    drag_origin_x: f32,
    pub reduced_motion: bool,
    pub look: LandingLook,
}

impl Default for UtilScrollSnapTypeDemo {
    fn default() -> Self {
        let mut demo = Self {
            strictness: ScrollSnapStrictness::Mandatory,
            align: ScrollSnapAlign::Center,
            scroll_x: Spring1D::spring_px(0.0),
            drag_origin_x: 0.0,
            reduced_motion: false,
            look: LandingLook::default(),
        };
        let initial = demo.anchor_offset_for_card(2);
        demo.scroll_x.snap(initial);
        demo.drag_origin_x = initial;
        demo
    }
}

impl UtilScrollSnapTypeDemo {
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    pub fn has_active_motion(&self) -> bool {
        self.scroll_x.is_moving()
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        self.scroll_x.step(dt_ms, self.reduced_motion)
    }

    fn align_index(&self) -> usize {
        match self.align {
            ScrollSnapAlign::Start => 0,
            ScrollSnapAlign::Center | ScrollSnapAlign::None => 1,
            ScrollSnapAlign::End => 2,
        }
    }

    fn snap_items(&self) -> [SnapItem; SNAP_CARD_COUNT] {
        std::array::from_fn(|i| SnapItem {
            start: SNAP_TRACK_PAD + (i as f32) * SNAP_STRIDE,
            size: SNAP_CARD_W,
            align: self.align,
            stop_always: false,
            margin_start: 0.0,
            margin_end: 0.0,
        })
    }

    fn anchor_offset_for_card(&self, idx: usize) -> f32 {
        let clamped_idx = idx.min(SNAP_CARD_COUNT - 1);
        let start = SNAP_TRACK_PAD + (clamped_idx as f32) * SNAP_STRIDE;
        let raw = match self.align {
            ScrollSnapAlign::Start => start - SNAP_SCROLL_PAD,
            ScrollSnapAlign::Center | ScrollSnapAlign::None => {
                start + SNAP_CARD_W * 0.5 - SNAP_VIEWPORT_W * 0.5
            }
            ScrollSnapAlign::End => start + SNAP_CARD_W - (SNAP_VIEWPORT_W - SNAP_SCROLL_PAD),
        };
        raw.clamp(0.0, SNAP_MAX_OFFSET)
    }

    pub fn active_card_index(&self) -> usize {
        let cur = self.scroll_x.value;
        let mut best = 0;
        let mut best_dist = f32::INFINITY;
        for i in 0..SNAP_CARD_COUNT {
            let d = (self.anchor_offset_for_card(i) - cur).abs();
            if d < best_dist {
                best_dist = d;
                best = i;
            }
        }
        best
    }

    pub fn state_mask(&self) -> u32 {
        let prox = u32::from(self.strictness == ScrollSnapStrictness::Proximity);
        let al = (self.align_index() as u32 & 0x3) << 1;
        let sx = (self.scroll_x.value.round().max(0.0) as u32 & 0xfff) << 4;
        let card = (self.active_card_index() as u32 & 0xf) << 16;
        prox | al | sx | card
    }

    fn settle_to_snap_target(&mut self, gesture_origin: f32) {
        let items = self.snap_items();
        let target = compute_snap_target(
            self.scroll_x.value,
            gesture_origin,
            &items,
            SNAP_VIEWPORT_W,
            SNAP_MAX_OFFSET,
            SNAP_SCROLL_PAD,
            SNAP_SCROLL_PAD,
            self.strictness,
        );
        self.scroll_x.set_target(target, self.reduced_motion);
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::SelectUtilPreset(idx) => {
                self.strictness = if idx % 2 == 0 {
                    ScrollSnapStrictness::Mandatory
                } else {
                    ScrollSnapStrictness::Proximity
                };
                self.settle_to_snap_target(self.scroll_x.value);
            }
            Msg::SnapSetAlign(idx) => {
                let card = self.active_card_index();
                self.align = match idx % 3 {
                    0 => ScrollSnapAlign::Start,
                    1 => ScrollSnapAlign::Center,
                    _ => ScrollSnapAlign::End,
                };
                let target = self.anchor_offset_for_card(card);
                self.scroll_x.set_target(target, self.reduced_motion);
            }
            Msg::SnapStep(delta) => {
                let cur = self.active_card_index() as i32;
                let next = (cur + delta).clamp(0, (SNAP_CARD_COUNT - 1) as i32) as usize;
                let target = self.anchor_offset_for_card(next);
                self.scroll_x.set_target(target, self.reduced_motion);
            }
            Msg::SnapPress(_) => {
                self.drag_origin_x = self.scroll_x.value;
            }
            Msg::SnapDrag(pt) => {
                let next = (self.drag_origin_x - pt.dx).clamp(0.0, SNAP_MAX_OFFSET);
                self.scroll_x.snap(next);
            }
            Msg::SnapRelease(_) => {
                self.settle_to_snap_target(self.drag_origin_x);
            }
            Msg::SnapWheel(dx, dy) => {
                let delta = if dx.abs() >= dy.abs() { dx } else { dy };
                let origin = self.scroll_x.value;
                let raw = (origin + delta).clamp(0.0, SNAP_MAX_OFFSET);
                self.scroll_x.value = raw;
                self.settle_to_snap_target(origin);
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let active_card = self.active_card_index();
        let guide_x = match self.align {
            ScrollSnapAlign::Start => SNAP_SCROLL_PAD,
            ScrollSnapAlign::Center | ScrollSnapAlign::None => SNAP_VIEWPORT_W * 0.5,
            ScrollSnapAlign::End => SNAP_VIEWPORT_W - SNAP_SCROLL_PAD,
        };
        let align_name = match self.align {
            ScrollSnapAlign::Start => "snap-start",
            ScrollSnapAlign::Center | ScrollSnapAlign::None => "snap-center",
            ScrollSnapAlign::End => "snap-end",
        };

        let top_bar = row_tw(
            [
                row_tw(
                    [
                        button(svg_tw(
                            icon_chevron_left(),
                            tw!("w-3.5 h-3.5 fill-none stroke-(--color-ink) stroke-[2]"),
                        ))
                        .on_press(Msg::SnapStep(-1))
                        .tw(tw!(
                            "w-7 h-7 rounded-lg bg-(--color-card) hover:bg-(--color-subtle) border border-(--color-line)/12 flex items-center justify-center cursor-pointer"
                        )),
                        button(svg_tw(
                            icon_chevron_right(),
                            tw!("w-3.5 h-3.5 fill-none stroke-(--color-ink) stroke-[2]"),
                        ))
                        .on_press(Msg::SnapStep(1))
                        .tw(tw!(
                            "w-7 h-7 rounded-lg bg-(--color-card) hover:bg-(--color-subtle) border border-(--color-line)/12 flex items-center justify-center cursor-pointer"
                        )),
                        text(format!(
                            "Card 0{} / {:.0}px",
                            active_card + 1,
                            self.scroll_x.value.round()
                        ))
                        .tw(tw!(
                            "text-[12px] font-semibold text-(--color-ink) tabular-nums pl-1"
                        )),
                    ],
                    tw!("gap-1.5 items-center"),
                ),
                box_tw(
                    text(format!("Alignment guide: {align_name}"))
                        .tw(tw!("text-[11px] font-semibold text-(--color-accent-hi)")),
                    tw!("px-2.5 py-1 rounded-full bg-(--color-accent)/12 border border-(--color-accent)/25"),
                ),
            ],
            tw!("w-[592px] items-center justify-between"),
        );

        const CARD_TITLES: [&str; SNAP_CARD_COUNT] = [
            "Daylight Scene",
            "Midnight Glass",
            "Studio Carbon",
            "Swiss Signal",
            "Archival Paper",
        ];

        let mut rail_layers: Vec<UiElement<'_>> = Vec::with_capacity(SNAP_CARD_COUNT + 3);
        rail_layers.push(box_tw(
            Space::new(),
            tw!("absolute inset-0 bg-(--color-card)/55"),
        ));

        let sx = (self.scroll_x.value * 10.0).round() / 10.0;
        for (i, title) in CARD_TITLES.iter().enumerate() {
            let card_left = SNAP_TRACK_PAD + (i as f32) * SNAP_STRIDE - sx;
            if card_left > SNAP_VIEWPORT_W + 24.0 || card_left + SNAP_CARD_W < -24.0 {
                continue;
            }
            let is_active = i == active_card;
            let card_cls = if is_active {
                tw!("w-[172px] h-[72px] p-3 rounded-xl bg-(--color-card) border-2 border-(--color-accent) shadow-md justify-between")
            } else {
                tw!("w-[172px] h-[72px] p-3 rounded-xl bg-(--color-card) border border-(--color-line)/12 shadow-xs opacity-80 justify-between")
            };
            let pos_style: IssStyle = cn![
                card_cls,
                tw!("absolute top-[13px]"),
                IssStyle::new().left_px(card_left),
            ];
            rail_layers.push(col_tw(
                [
                    row_tw(
                        [
                            text(format!("0{}", i + 1)).tw(tw!(
                                "text-[11px] font-semibold text-(--color-accent-hi) tabular-nums"
                            )),
                            text(align_name)
                                .tw(tw!("text-[10px] font-medium text-(--color-mono)")),
                        ],
                        tw!("w-full items-center justify-between"),
                    ),
                    text(*title).tw(tw!("text-[12.5px] font-semibold text-(--color-ink)")),
                ],
                pos_style,
            ));
        }

        // Crisp vertical alignment guide line + top marker dot
        rail_layers.push(box_tw(
            Space::new(),
            cn![
                tw!("absolute top-0 bottom-0 w-[2px] bg-(--color-warm) pointer-events-none"),
                IssStyle::new().left_px(guide_x - 1.0),
            ],
        ));
        rail_layers.push(box_tw(
            Space::new(),
            cn![
                tw!("absolute top-1 w-2.5 h-2.5 rounded-full bg-(--color-warm) shadow-xs pointer-events-none"),
                IssStyle::new().left_px(guide_x - 5.0),
            ],
        ));

        let rail = DragSurfaceWidget::new(
            stack_tw(
                rail_layers,
                tw!("relative w-[592px] h-[98px] rounded-xl border border-(--color-line)/12 overflow-hidden"),
            ),
            Interaction::Grab,
            Interaction::Grabbing,
        )
        .on_press(Msg::SnapPress)
        .on_drag(Msg::SnapDrag)
        .on_release(Msg::SnapRelease)
        .on_wheel(Msg::SnapWheel)
        .on_nudge(Msg::SnapStep);

        let stage = box_tw(
            col_tw(
                [top_bar, rail.into()],
                tw!("gap-2 items-center justify-center"),
            ),
            tw!("w-full h-full bg-(--color-surface) rounded-xl flex items-center justify-center"),
        );

        let strict_idx = usize::from(self.strictness == ScrollSnapStrictness::Proximity);
        let align_idx = self.align_index();
        let make_pill = |lbl: &'static str, active: bool, msg: Msg| -> UiElement<'_> {
            let (cls, txt_cls) = if active {
                (
                    tw!("px-3 py-1.5 rounded-full bg-(--color-accent) shadow-sm cursor-pointer"),
                    tw!("text-[11.5px] font-semibold text-(--color-on-accent)"),
                )
            } else {
                (
                    tw!("px-3 py-1.5 rounded-full bg-(--color-card) hover:bg-(--color-subtle) border border-(--color-line)/12 cursor-pointer"),
                    tw!("text-[11.5px] font-medium text-(--color-ink-2)"),
                )
            };
            button(text(lbl).tw(txt_cls)).on_press(msg).tw(cls)
        };

        let footer = row_tw(
            [
                make_pill("snap-mandatory", strict_idx == 0, Msg::SelectUtilPreset(0)),
                make_pill("snap-proximity", strict_idx == 1, Msg::SelectUtilPreset(1)),
                box_tw(Space::new(), tw!("w-px h-4 bg-(--color-line)/16 mx-1")),
                make_pill("snap-start", align_idx == 0, Msg::SnapSetAlign(0)),
                make_pill("snap-center", align_idx == 1, Msg::SnapSetAlign(1)),
                make_pill("snap-end", align_idx == 2, Msg::SnapSetAlign(2)),
            ],
            tw!("gap-1.5 items-center justify-center"),
        );

        util_shell(self.look, stage, footer)
    }
}

// ============================================================================
// 6. `util-transition-property`
// ============================================================================

const TRANSITION_DURATION_MS: f32 = 300.0;

pub struct UtilTransitionPropertyDemo {
    pub preset: usize,
    pub toggled: bool,
    pub hovered: bool,
    effective: bool,
    from_style: IssStyle,
    to_style: IssStyle,
    current_style: IssStyle,
    pub elapsed_ms: f32,
    pub animating: bool,
    pub reduced_motion: bool,
    pub look: LandingLook,
}

impl Default for UtilTransitionPropertyDemo {
    fn default() -> Self {
        let base = Self::target_style(0, false);
        Self {
            preset: 0,
            toggled: false,
            hovered: false,
            effective: false,
            from_style: base.clone(),
            to_style: base.clone(),
            current_style: base,
            elapsed_ms: TRANSITION_DURATION_MS,
            animating: false,
            reduced_motion: false,
            look: LandingLook::default(),
        }
    }
}

impl UtilTransitionPropertyDemo {
    fn transition_token(preset: usize) -> iss::TwStyle {
        match preset {
            0 => tw!("transition-all duration-300 ease-out"),
            1 => tw!("transition-colors duration-300 ease-out"),
            2 => tw!("transition-transform duration-300 ease-out"),
            3 => tw!("transition-opacity duration-300 ease-out"),
            _ => tw!("transition-none"),
        }
    }

    fn target_style(preset: usize, active: bool) -> IssStyle {
        let state_cls = if active {
            tw!("w-[224px] h-[74px] px-4 py-3 gap-3 rounded-xl bg-amber-500 border border-[#111622]/18 shadow-xl scale-110 rotate-3 translate-x-2 opacity-50 items-center cursor-pointer")
        } else {
            tw!("w-[224px] h-[74px] px-4 py-3 gap-3 rounded-xl bg-sky-600 border border-white/22 shadow-md scale-100 rotate-0 translate-x-0 opacity-100 items-center cursor-pointer")
        };
        cn![state_cls, Self::transition_token(preset)]
    }

    fn retarget(&mut self, next_active: bool) {
        self.effective = next_active;
        self.from_style = self.current_style.clone();
        self.to_style = Self::target_style(self.preset, next_active);
        if self.preset == 4 || self.reduced_motion {
            self.elapsed_ms = TRANSITION_DURATION_MS;
            self.current_style = self.to_style.clone();
            self.animating = false;
        } else {
            self.elapsed_ms = 0.0;
            self.current_style = interpolate_styles(&self.from_style, &self.to_style, 0.0);
            self.animating = true;
        }
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced && self.animating {
            self.elapsed_ms = TRANSITION_DURATION_MS;
            self.current_style = self.to_style.clone();
            self.animating = false;
        }
    }

    pub fn has_active_motion(&self) -> bool {
        self.animating
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        if !self.animating {
            return false;
        }
        self.elapsed_ms = (self.elapsed_ms + dt_ms).min(TRANSITION_DURATION_MS);
        self.current_style =
            interpolate_styles(&self.from_style, &self.to_style, self.elapsed_ms);
        if self.elapsed_ms >= TRANSITION_DURATION_MS {
            self.current_style = self.to_style.clone();
            self.animating = false;
        }
        true
    }

    pub fn state_mask(&self) -> u32 {
        (self.preset as u32 & 0x7)
            | (u32::from(self.toggled) << 3)
            | (u32::from(self.hovered) << 4)
            | (u32::from(self.animating) << 5)
            | ((self.elapsed_ms.round() as u32 & 0x3ff) << 8)
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::SelectUtilPreset(idx) => {
                self.preset = idx % 5;
                self.toggled = !self.toggled;
                let want = self.toggled ^ self.hovered;
                self.retarget(want);
            }
            Msg::TransitionToggleState => {
                self.toggled = !self.toggled;
                let want = self.toggled ^ self.hovered;
                if want != self.effective {
                    self.retarget(want);
                }
            }
            Msg::TransitionHoverMove(_, _) if !self.hovered => {
                self.hovered = true;
                let want = self.toggled ^ self.hovered;
                if want != self.effective {
                    self.retarget(want);
                }
            }
            Msg::TransitionHoverLeave if self.hovered => {
                self.hovered = false;
                let want = self.toggled ^ self.hovered;
                if want != self.effective {
                    self.retarget(want);
                }
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let on_dark_fg = self.effective;
        let icon_stroke = if on_dark_fg {
            tw!("w-4 h-4 fill-none stroke-[#111622] stroke-[1.9]")
        } else {
            tw!("w-4 h-4 fill-none stroke-white stroke-[1.9]")
        };
        let badge_cls = if on_dark_fg {
            tw!("w-9 h-9 rounded-lg bg-[#111622]/14 border border-[#111622]/18 flex items-center justify-center")
        } else {
            tw!("w-9 h-9 rounded-lg bg-white/18 border border-white/25 flex items-center justify-center")
        };
        let title_cls = if on_dark_fg {
            tw!("text-[13px] font-semibold text-[#111622]")
        } else {
            tw!("text-[13px] font-semibold text-white")
        };
        let sub_cls = if on_dark_fg {
            tw!("text-[11px] font-medium text-[#111622]/80")
        } else {
            tw!("text-[11px] font-medium text-white/85")
        };

        let rendered_style: IssStyle = cn![self.current_style.clone(), tw!("transition-none")];
        let specimen_card = button(row_tw(
            [
                box_tw(svg_tw(icon_sparkles(), icon_stroke), badge_cls),
                col_tw(
                    [
                        text(if self.effective {
                            "Active State"
                        } else {
                            "Rest State"
                        })
                        .tw(title_cls),
                        text("Hover or toggle").tw(sub_cls),
                    ],
                    tw!("gap-0.5"),
                ),
            ],
            tw!("gap-3 items-center"),
        ))
        .on_press(Msg::TransitionToggleState)
        .tw(rendered_style);

        let grid_backdrop = stack_tw(
            [
                box_tw(
                    Space::new(),
                    tw!("absolute inset-0 bg-(--color-card) rounded-xl"),
                ),
                row_tw(
                    [
                        box_tw(Space::new(), tw!("flex-1 h-full border-r border-(--color-line)/8")),
                        box_tw(
                            Space::new(),
                            tw!("flex-1 h-full border-r border-(--color-line)/8 bg-(--color-line)/4"),
                        ),
                        box_tw(Space::new(), tw!("flex-1 h-full border-r border-(--color-line)/8")),
                        box_tw(
                            Space::new(),
                            tw!("flex-1 h-full border-r border-(--color-line)/8 bg-(--color-line)/4"),
                        ),
                        box_tw(Space::new(), tw!("flex-1 h-full border-r border-(--color-line)/8")),
                        box_tw(Space::new(), tw!("flex-1 h-full bg-(--color-line)/4")),
                    ],
                    tw!("absolute inset-0"),
                ),
                box_tw(
                    Space::new(),
                    tw!("absolute top-3 left-6 w-14 h-14 rounded-full bg-(--color-accent)/22"),
                ),
                box_tw(
                    Space::new(),
                    tw!("absolute bottom-3 right-6 w-16 h-9 rounded-lg bg-(--color-warm)/22"),
                ),
                box_tw(
                    PointerStageWidget::new(
                        specimen_card,
                        Msg::TransitionHoverMove,
                        Msg::TransitionHoverLeave,
                    ),
                    tw!("absolute inset-0 flex items-center justify-center"),
                ),
            ],
            tw!("w-[348px] h-[126px] rounded-xl overflow-hidden border border-(--color-line)/10"),
        );

        let (c_col, c_xfm, c_opa) = match self.preset {
            0 => (true, true, true),
            1 => (true, false, false),
            2 => (false, true, false),
            3 => (false, false, true),
            _ => (false, false, false),
        };
        let chan_chip = |lbl: &'static str, on: bool| {
            if on {
                box_tw(
                    text(lbl).tw(tw!("text-[10px] font-semibold text-(--color-accent-hi)")),
                    tw!("px-2 py-0.5 rounded-full bg-(--color-accent)/12 border border-(--color-accent)/28"),
                )
            } else {
                box_tw(
                    text(lbl).tw(tw!("text-[10px] font-medium text-(--color-mono)")),
                    tw!("px-2 py-0.5 rounded-full bg-(--color-subtle)"),
                )
            }
        };

        let controls = col_tw(
            [
                button(
                    text(if self.toggled {
                        "Reset Rest State"
                    } else {
                        "Toggle Active State"
                    })
                    .tw(tw!("text-[12px] font-semibold text-(--color-on-accent)")),
                )
                .on_press(Msg::TransitionToggleState)
                .tw(tw!(
                    "w-full py-2 rounded-xl bg-(--color-accent) hover:opacity-92 shadow-xs flex items-center justify-center cursor-pointer"
                )),
                row_tw(
                    [
                        chan_chip("Colors", c_col),
                        chan_chip("Transform", c_xfm),
                        chan_chip("Opacity", c_opa),
                    ],
                    tw!("w-full gap-1 items-center justify-between"),
                ),
                text(if self.preset == 4 {
                    String::from("0ms instant snap")
                } else {
                    format!("{:.0}ms / 300ms ease-out", self.elapsed_ms)
                })
                .tw(tw!(
                    "text-[11px] font-medium text-(--color-mono) tabular-nums"
                )),
            ],
            tw!("w-[224px] h-[126px] p-3.5 justify-between rounded-xl bg-(--color-card) border border-(--color-line)/10 shadow-xs"),
        );

        let stage = box_tw(
            row_tw(
                [grid_backdrop, controls],
                tw!("gap-3.5 items-center justify-center"),
            ),
            tw!("w-full h-full bg-(--color-surface) rounded-xl flex items-center justify-center"),
        );

        util_shell(
            self.look,
            stage,
            preset_pills_compact(
                &[
                    "transition-all",
                    "transition-colors",
                    "transition-transform",
                    "transition-opacity",
                    "transition-none",
                ],
                self.preset,
            ),
        )
    }
}

// ============================================================================
// 7. `util-animation`
// ============================================================================

pub struct UtilAnimationDemo {
    pub preset: usize,
    pub playing: bool,
    pub time_secs: f32,
    pub reduced_motion: bool,
    pub look: LandingLook,
}

impl Default for UtilAnimationDemo {
    fn default() -> Self {
        Self {
            preset: 0,
            playing: true,
            time_secs: 0.0,
            reduced_motion: false,
            look: LandingLook::default(),
        }
    }
}

impl UtilAnimationDemo {
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    pub fn has_active_motion(&self) -> bool {
        self.playing && !self.reduced_motion
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        if !self.playing || self.reduced_motion {
            return false;
        }
        self.time_secs = (self.time_secs + dt_ms / 1000.0).rem_euclid(60.0);
        true
    }

    pub fn state_mask(&self) -> u32 {
        (self.preset as u32 & 0x7) | (u32::from(self.playing) << 8)
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::SelectUtilPreset(idx) => {
                self.preset = idx % 4;
                self.time_secs = 0.0;
            }
            Msg::AnimationTogglePlay => {
                self.playing = !self.playing;
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let eff_t = if self.reduced_motion {
            0.0
        } else {
            self.time_secs
        };

        let (specimen, spec_title, telemetry) = match self.preset {
            // animate-spin
            0 => {
                let frame = eval_animation_frame(AnimationPreset::Spin, eff_t, 1.0);
                let deg = frame.rotate_deg.unwrap_or(0.0);
                let rotor_style: IssStyle = cn![
                    tw!("w-16 h-16 rounded-2xl bg-(--color-card) border-2 border-(--color-accent) shadow-md flex items-center justify-center"),
                    IssStyle::new().rotate(deg),
                ];
                let node = stack_tw(
                    [
                        box_tw(
                            box_tw(
                                Space::new(),
                                tw!("w-24 h-24 rounded-full border border-dashed border-(--color-line)/15"),
                            ),
                            tw!("absolute inset-0 flex items-center justify-center"),
                        ),
                        box_tw(
                            box_tw(
                                svg_tw(
                                    icon_rotor(),
                                    tw!("w-7 h-7 fill-none stroke-(--color-accent-hi) stroke-[2]"),
                                ),
                                rotor_style,
                            ),
                            tw!("absolute inset-0 flex items-center justify-center"),
                        ),
                    ],
                    tw!("w-full h-full"),
                );
                (
                    node,
                    "1s linear infinite",
                    format!("{deg:03.0}° rotation"),
                )
            }
            // animate-ping
            1 => {
                let frame = eval_animation_frame(AnimationPreset::Ping, eff_t, 0.85);
                let sc = frame.scale.unwrap_or(1.0).clamp(1.0, 2.0);
                let op = frame.opacity.unwrap_or(0.85).clamp(0.0, 1.0);
                let ring_style: IssStyle = cn![
                    tw!("w-12 h-12 rounded-full bg-(--color-accent)"),
                    IssStyle::new().scale_factor(sc).opacity_f32(op),
                ];
                let node = stack_tw(
                    [
                        box_tw(
                            box_tw(Space::new(), ring_style),
                            tw!("absolute inset-0 flex items-center justify-center"),
                        ),
                        box_tw(
                            box_tw(
                                svg_tw(
                                    icon_beacon(),
                                    tw!("w-5 h-5 fill-none stroke-(--color-on-accent) stroke-[2]"),
                                ),
                                tw!("w-12 h-12 rounded-full bg-(--color-accent) shadow-md flex items-center justify-center"),
                            ),
                            tw!("absolute inset-0 flex items-center justify-center"),
                        ),
                    ],
                    tw!("w-full h-full"),
                );
                (
                    node,
                    "1s cubic-bezier(0, 0, 0.2, 1)",
                    format!("{sc:.2}x / {:.0}% alpha", op * 100.0),
                )
            }
            // animate-pulse
            2 => {
                let frame = eval_animation_frame(AnimationPreset::Pulse, eff_t, 1.0);
                let op = frame.opacity.unwrap_or(1.0).clamp(0.4, 1.0);
                let skel_style: IssStyle = cn![
                    tw!("w-[236px] p-3.5 gap-3 rounded-xl bg-(--color-surface) border border-(--color-line)/12 shadow-xs items-center"),
                    IssStyle::new().opacity_f32(op),
                ];
                let skel = row_tw(
                    [
                        box_tw(
                            Space::new(),
                            tw!("w-9 h-9 rounded-full bg-(--color-accent)/35"),
                        ),
                        col_tw(
                            [
                                box_tw(
                                    Space::new(),
                                    tw!("w-28 h-2.5 rounded-full bg-(--color-ink)/25"),
                                ),
                                box_tw(
                                    Space::new(),
                                    tw!("w-20 h-2 rounded-full bg-(--color-ink)/15"),
                                ),
                            ],
                            tw!("gap-2"),
                        ),
                    ],
                    skel_style,
                );
                let node = box_tw(skel, tw!("w-full h-full flex items-center justify-center"));
                (
                    node,
                    "2s ease-in-out breathing",
                    format!("{:.0}% opacity", op * 100.0),
                )
            }
            // animate-bounce
            _ => {
                let frame = eval_animation_frame(AnimationPreset::Bounce, eff_t, 1.0);
                let ty_pct = frame.translate_y_pct.unwrap_or(-25.0);
                let ty_px = (ty_pct / 100.0) * 56.0;
                let shadow_scale = (1.0 + ty_pct / 60.0).clamp(0.55, 1.0);
                let badge_style: IssStyle = cn![
                    tw!("px-4 py-2.5 gap-2 rounded-xl bg-(--color-accent) shadow-md items-center"),
                    IssStyle::new().translate_y_px(ty_px),
                ];
                let shadow_style: IssStyle = cn![
                    tw!("w-16 h-2 rounded-full bg-(--color-ink)/15"),
                    IssStyle::new().scale_factor(shadow_scale),
                ];
                let node = col_tw(
                    [
                        row_tw(
                            [
                                svg_tw(
                                    icon_arrow_down(),
                                    tw!("w-4 h-4 fill-none stroke-(--color-on-accent) stroke-[2]"),
                                ),
                                text("New Release").tw(tw!(
                                    "text-[12.5px] font-semibold text-(--color-on-accent)"
                                )),
                            ],
                            badge_style,
                        ),
                        box_tw(Space::new(), shadow_style),
                    ],
                    tw!("w-full h-full pt-3 gap-2 items-center justify-center"),
                );
                (
                    node,
                    "1s vertical bounce curve",
                    format!("Y {ty_px:+.1}px offset"),
                )
            }
        };

        let arena = box_tw(
            specimen,
            tw!("w-[348px] h-[126px] rounded-xl bg-(--color-card) border border-(--color-line)/10 overflow-hidden"),
        );

        let play_btn = button(row_tw(
            [
                svg_tw(
                    if self.playing {
                        icon_pause()
                    } else {
                        icon_play()
                    },
                    tw!("w-3.5 h-3.5 fill-none stroke-(--color-on-accent) stroke-[2.1]"),
                ),
                text(if self.playing { "Pause" } else { "Play" })
                    .tw(tw!("text-[12px] font-semibold text-(--color-on-accent)")),
            ],
            tw!("gap-2 items-center justify-center"),
        ))
        .on_press(Msg::AnimationTogglePlay)
        .tw(tw!(
            "w-full py-2 rounded-xl bg-(--color-accent) hover:opacity-92 shadow-xs flex items-center justify-center cursor-pointer"
        ));

        let control_card = col_tw(
            [
                play_btn,
                col_tw(
                    [
                        text(spec_title).tw(tw!("text-[11px] font-medium text-(--color-ink-2)")),
                        text(telemetry).tw(tw!(
                            "text-[12px] font-semibold text-(--color-accent-hi) tabular-nums"
                        )),
                    ],
                    tw!("gap-0.5"),
                ),
            ],
            tw!("w-[224px] h-[126px] p-3.5 justify-between rounded-xl bg-(--color-card) border border-(--color-line)/10 shadow-xs"),
        );

        let stage = box_tw(
            row_tw(
                [arena, control_card],
                tw!("gap-3.5 items-center justify-center"),
            ),
            tw!("w-full h-full bg-(--color-surface) rounded-xl flex items-center justify-center"),
        );

        util_shell(
            self.look,
            stage,
            preset_pills(
                &[
                    "animate-spin",
                    "animate-ping",
                    "animate-pulse",
                    "animate-bounce",
                ],
                self.preset,
            ),
        )
    }
}

// ============================================================================
// 8. `util-accent-color`
// ============================================================================

pub struct UtilAccentColorDemo {
    pub preset: usize,
    pub check_sync: bool,
    pub check_cache: bool,
    pub radio_choice: usize,
    pub slider_val: f32,
    pub look: LandingLook,
}

impl Default for UtilAccentColorDemo {
    fn default() -> Self {
        Self {
            preset: 0,
            check_sync: true,
            check_cache: true,
            radio_choice: 0,
            slider_val: 72.0,
            look: LandingLook::default(),
        }
    }
}

impl UtilAccentColorDemo {
    pub fn state_mask(&self) -> u32 {
        (self.preset as u32 & 0x7)
            | (u32::from(self.check_sync) << 3)
            | (u32::from(self.check_cache) << 4)
            | (((self.radio_choice & 1) as u32) << 5)
            | ((self.slider_val.round() as u32 & 0xff) << 8)
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::SelectUtilPreset(idx) => {
                self.preset = idx % 4;
            }
            Msg::AccentToggleSync(v) => {
                self.check_sync = v;
            }
            Msg::AccentToggleCache(v) => {
                self.check_cache = v;
            }
            Msg::AccentSelectRadio(v) => {
                self.radio_choice = v % 2;
            }
            Msg::AccentSlide(v) => {
                self.slider_val = v.clamp(0.0, 100.0);
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let (ctrl_cls, slider_cls, contrast_note) = match self.preset {
            0 => (
                tw!("accent-sky-500 text-xs text-(--color-ink) cursor-pointer"),
                tw!("w-full accent-sky-500 cursor-pointer"),
                "White WCAG mark on sky-500",
            ),
            1 => (
                tw!("accent-amber-500 text-xs text-(--color-ink) cursor-pointer"),
                tw!("w-full accent-amber-500 cursor-pointer"),
                "Dark WCAG mark on amber-500",
            ),
            2 => (
                tw!("accent-rose-500 text-xs text-(--color-ink) cursor-pointer"),
                tw!("w-full accent-rose-500 cursor-pointer"),
                "White WCAG mark on rose-500",
            ),
            _ => {
                if self.look.is_dark() {
                    (
                        tw!("accent-slate-100 text-xs text-(--color-ink) cursor-pointer"),
                        tw!("w-full accent-slate-100 cursor-pointer"),
                        "Dark WCAG mark on light ink",
                    )
                } else {
                    (
                        tw!("accent-slate-900 text-xs text-(--color-ink) cursor-pointer"),
                        tw!("w-full accent-slate-900 cursor-pointer"),
                        "White WCAG mark on carbon ink",
                    )
                }
            }
        };

        let col_checks = col_tw(
            [
                text("Checkboxes").tw(tw!("text-[11px] font-semibold text-(--color-mono)")),
                checkbox(self.check_sync)
                    .label("Sync tokens")
                    .on_toggle(Msg::AccentToggleSync)
                    .tw(ctrl_cls),
                checkbox(self.check_cache)
                    .label("Layer cache")
                    .on_toggle(Msg::AccentToggleCache)
                    .tw(ctrl_cls),
            ],
            tw!("gap-2.5"),
        );

        let col_radios = col_tw(
            [
                text("Radios").tw(tw!("text-[11px] font-semibold text-(--color-mono)")),
                radio(
                    "Lossless",
                    0usize,
                    Some(self.radio_choice),
                    Msg::AccentSelectRadio,
                )
                .tw(ctrl_cls),
                radio(
                    "Balanced",
                    1usize,
                    Some(self.radio_choice),
                    Msg::AccentSelectRadio,
                )
                .tw(ctrl_cls),
            ],
            tw!("gap-2.5"),
        );

        let col_slider = col_tw(
            [
                row_tw(
                    [
                        text("Range slider")
                            .tw(tw!("text-[11px] font-semibold text-(--color-mono)")),
                        text(format!("{:.0}%", self.slider_val.round())).tw(tw!(
                            "text-[12px] font-semibold text-(--color-ink) tabular-nums"
                        )),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
                slider(0.0..=100.0, self.slider_val, Msg::AccentSlide).tw(slider_cls),
                text(contrast_note).tw(tw!("text-[10.5px] font-medium text-(--color-mono)")),
            ],
            tw!("w-[196px] gap-2"),
        );

        let card = row_tw(
            [
                col_checks,
                box_tw(Space::new(), tw!("w-px h-16 bg-(--color-line)/10")),
                col_radios,
                box_tw(Space::new(), tw!("w-px h-16 bg-(--color-line)/10")),
                col_slider,
            ],
            tw!("w-[568px] px-5 py-3.5 rounded-xl bg-(--color-card) border border-(--color-line)/12 shadow-sm items-center justify-between gap-4"),
        );

        let stage = box_tw(
            card,
            tw!("w-full h-full bg-(--color-surface) rounded-xl flex items-center justify-center"),
        );

        util_shell(
            self.look,
            stage,
            preset_pills(
                &[
                    "accent-sky-500",
                    "accent-amber-500",
                    "accent-rose-500",
                    "accent-ink",
                ],
                self.preset,
            ),
        )
    }
}
