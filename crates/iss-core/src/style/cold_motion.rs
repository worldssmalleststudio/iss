//! Transition, animation, SVG paint, accessibility enums, and [`ColdMotionSvg`].

use crate::color::IssColor;

/// CSS `transition-property` preset (`#144`: `transition`, `transition-all`, `transition-colors`,
/// `transition-opacity`, `transition-shadow`, `transition-transform`, `transition-none`, `transition-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TransitionProperty {
    Default = 1,
    All = 2,
    Colors = 3,
    Opacity = 4,
    Shadow = 5,
    Transform = 6,
    None = 7,
    Custom = 8,
}

/// CSS `transition-behavior` (`#145`: `transition-normal`, `transition-discrete`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TransitionBehavior {
    Normal = 1,
    Discrete = 2,
}

/// CSS `transition-timing-function` (`#147`: `ease-linear`, `ease-in`, `ease-out`, `ease-in-out`,
/// `ease-initial`, `ease-[cubic-bezier(...)]`, `ease-[steps(...)]`, or custom arbitrary string).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TransitionTiming {
    Linear = 1,
    In = 2,
    Out = 3,
    InOut = 4,
    Initial = 5,
    CubicBezier = 6,
    Steps = 7,
    Custom = 8,
}

/// Step position keyword for CSS `steps(count, position)` easing functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum StepPosition {
    #[default]
    JumpEnd = 0,
    JumpStart = 1,
    JumpNone = 2,
    JumpBoth = 3,
}

/// CSS `animation` preset (`#149`: `animate-none`, `animate-spin`, `animate-ping`, `animate-pulse`,
/// `animate-bounce`, or arbitrary `animate-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AnimationPreset {
    None = 1,
    Spin = 2,
    Ping = 3,
    Pulse = 4,
    Bounce = 5,
    Custom = 6,
}

/// CSS SVG `fill` / `stroke` paint value (`#181`, `#182`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvgPaint {
    None,
    Inherit,
    Current,
    Color(IssColor),
}

/// CSS `forced-color-adjust` (`#184`: `forced-color-adjust-auto`, `forced-color-adjust-none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ForcedColorAdjust {
    Auto = 1,
    None = 2,
}

/// Compact out-of-line storage (`40 B`, single CPU cache line, hard budget `<= 40 B`) for
/// Section 11 Transitions & Animation (`#144..#149`), Section 14 SVG (`#181..#183`), and
/// Section 15 Accessibility (`#184` + `sr-only` / `not-sr-only`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdMotionSvg {
    /// Bitpacked transition, animation, SVG paint, stroke-width, forced-color-adjust, and sr-only flags.
    pub flags: u32,
    /// Transition duration in milliseconds (when `DURATION_MODE == 1`).
    pub duration_ms: f32,
    /// Transition delay in milliseconds (when `DELAY_MODE == 1`).
    pub delay_ms: f32,
    /// Arbitrary cubic-bezier control points `[x1, y1, x2, y2]` when `TIMING == CubicBezier`,
    /// or `[steps_count as f32, 0, 0, 0]` when `TIMING == Steps` (mutually exclusive modes,
    /// lossless integer representation for all `u16` in `1..=65535`).
    pub bezier: [f32; 4],
    /// SVG `fill` RGBA color (when `FILL_MODE == 4`).
    pub fill_color: IssColor,
    /// SVG `stroke` RGBA color (when `STROKE_MODE == 4`).
    pub stroke_color: IssColor,
    /// SVG `stroke-width` numeric value (when `HAS_STROKE_WIDTH` is set).
    pub stroke_width: f32,
}

impl Default for ColdMotionSvg {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdMotionSvg {
    const TRANS_PROP_SHIFT: u32 = 0;
    const TRANS_PROP_MASK: u32 = 0xF << Self::TRANS_PROP_SHIFT;
    const TRANS_BEHAVIOR_SHIFT: u32 = 4;
    const TRANS_BEHAVIOR_MASK: u32 = 0x3 << Self::TRANS_BEHAVIOR_SHIFT;
    const DURATION_MODE_SHIFT: u32 = 6;
    const DURATION_MODE_MASK: u32 = 0x3 << Self::DURATION_MODE_SHIFT;
    const DELAY_MODE_SHIFT: u32 = 8;
    const DELAY_MODE_MASK: u32 = 0x3 << Self::DELAY_MODE_SHIFT;
    const TIMING_MODE_SHIFT: u32 = 10;
    const TIMING_MODE_MASK: u32 = 0xF << Self::TIMING_MODE_SHIFT;
    const STEP_POS_SHIFT: u32 = 14;
    const STEP_POS_MASK: u32 = 0x3 << Self::STEP_POS_SHIFT;
    const ANIMATION_SHIFT: u32 = 16;
    const ANIMATION_MASK: u32 = 0x7 << Self::ANIMATION_SHIFT;
    const FILL_MODE_SHIFT: u32 = 19;
    const FILL_MODE_MASK: u32 = 0x7 << Self::FILL_MODE_SHIFT;
    const STROKE_MODE_SHIFT: u32 = 22;
    const STROKE_MODE_MASK: u32 = 0x7 << Self::STROKE_MODE_SHIFT;
    pub const HAS_STROKE_WIDTH: u32 = 1 << 25;
    pub const STROKE_WIDTH_IS_PX: u32 = 1 << 26;
    const FORCED_COLOR_SHIFT: u32 = 27;
    const FORCED_COLOR_MASK: u32 = 0x3 << Self::FORCED_COLOR_SHIFT;
    const SR_ONLY_SHIFT: u32 = 29;
    const SR_ONLY_MASK: u32 = 0x3 << Self::SR_ONLY_SHIFT;

    pub const EMPTY: Self = Self {
        flags: 0,
        duration_ms: 0.0,
        delay_ms: 0.0,
        bezier: [0.0; 4],
        fill_color: IssColor::TRANSPARENT,
        stroke_color: IssColor::TRANSPARENT,
        stroke_width: 0.0,
    };

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.flags == 0
    }

    #[inline]
    pub const fn transition_property(&self) -> Option<TransitionProperty> {
        match (self.flags & Self::TRANS_PROP_MASK) >> Self::TRANS_PROP_SHIFT {
            1 => Some(TransitionProperty::Default),
            2 => Some(TransitionProperty::All),
            3 => Some(TransitionProperty::Colors),
            4 => Some(TransitionProperty::Opacity),
            5 => Some(TransitionProperty::Shadow),
            6 => Some(TransitionProperty::Transform),
            7 => Some(TransitionProperty::None),
            8 => Some(TransitionProperty::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_transition_property(&mut self, v: Option<TransitionProperty>) {
        let code = match v {
            Some(x) => x as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::TRANS_PROP_MASK) | (code << Self::TRANS_PROP_SHIFT);
    }

    #[inline]
    pub const fn transition_behavior(&self) -> Option<TransitionBehavior> {
        match (self.flags & Self::TRANS_BEHAVIOR_MASK) >> Self::TRANS_BEHAVIOR_SHIFT {
            1 => Some(TransitionBehavior::Normal),
            2 => Some(TransitionBehavior::Discrete),
            _ => None,
        }
    }

    #[inline]
    pub fn set_transition_behavior(&mut self, v: Option<TransitionBehavior>) {
        let code = match v {
            Some(x) => x as u32,
            None => 0,
        };
        self.flags =
            (self.flags & !Self::TRANS_BEHAVIOR_MASK) | (code << Self::TRANS_BEHAVIOR_SHIFT);
    }

    #[inline]
    pub const fn duration_mode(&self) -> u8 {
        ((self.flags & Self::DURATION_MODE_MASK) >> Self::DURATION_MODE_SHIFT) as u8
    }

    #[inline]
    pub const fn duration_ms(&self) -> Option<f32> {
        if self.duration_mode() == 1 {
            Some(self.duration_ms)
        } else {
            None
        }
    }

    #[inline]
    pub const fn duration_initial(&self) -> bool {
        self.duration_mode() == 2
    }

    #[inline]
    pub const fn duration_is_custom(&self) -> bool {
        self.duration_mode() == 3
    }

    #[inline]
    pub fn set_duration_ms(&mut self, ms: f32) {
        self.flags = (self.flags & !Self::DURATION_MODE_MASK) | (1 << Self::DURATION_MODE_SHIFT);
        self.duration_ms = ms.max(0.0);
    }

    #[inline]
    pub fn set_duration_initial(&mut self) {
        self.flags = (self.flags & !Self::DURATION_MODE_MASK) | (2 << Self::DURATION_MODE_SHIFT);
        self.duration_ms = 0.0;
    }

    #[inline]
    pub fn set_duration_custom(&mut self) {
        self.flags = (self.flags & !Self::DURATION_MODE_MASK) | (3 << Self::DURATION_MODE_SHIFT);
        self.duration_ms = 0.0;
    }

    #[inline]
    pub const fn delay_mode(&self) -> u8 {
        ((self.flags & Self::DELAY_MODE_MASK) >> Self::DELAY_MODE_SHIFT) as u8
    }

    #[inline]
    pub const fn delay_ms(&self) -> Option<f32> {
        if self.delay_mode() == 1 {
            Some(self.delay_ms)
        } else {
            None
        }
    }

    #[inline]
    pub const fn delay_is_custom(&self) -> bool {
        self.delay_mode() == 2
    }

    #[inline]
    pub fn set_delay_ms(&mut self, ms: f32) {
        self.flags = (self.flags & !Self::DELAY_MODE_MASK) | (1 << Self::DELAY_MODE_SHIFT);
        self.delay_ms = ms;
    }

    #[inline]
    pub fn set_delay_custom(&mut self) {
        self.flags = (self.flags & !Self::DELAY_MODE_MASK) | (2 << Self::DELAY_MODE_SHIFT);
        self.delay_ms = 0.0;
    }

    #[inline]
    pub const fn timing(&self) -> Option<TransitionTiming> {
        match (self.flags & Self::TIMING_MODE_MASK) >> Self::TIMING_MODE_SHIFT {
            1 => Some(TransitionTiming::Linear),
            2 => Some(TransitionTiming::In),
            3 => Some(TransitionTiming::Out),
            4 => Some(TransitionTiming::InOut),
            5 => Some(TransitionTiming::Initial),
            6 => Some(TransitionTiming::CubicBezier),
            7 => Some(TransitionTiming::Steps),
            8 => Some(TransitionTiming::Custom),
            _ => None,
        }
    }

    #[inline]
    pub const fn timing_bezier(&self) -> Option<[f32; 4]> {
        match self.timing() {
            Some(TransitionTiming::In) => Some([0.4, 0.0, 1.0, 1.0]),
            Some(TransitionTiming::Out) => Some([0.0, 0.0, 0.2, 1.0]),
            Some(TransitionTiming::InOut) => Some([0.4, 0.0, 0.2, 1.0]),
            Some(TransitionTiming::CubicBezier) => Some(self.bezier),
            _ => None,
        }
    }

    #[inline]
    pub const fn timing_steps(&self) -> Option<(u16, StepPosition)> {
        if matches!(self.timing(), Some(TransitionTiming::Steps)) {
            let pos = match (self.flags & Self::STEP_POS_MASK) >> Self::STEP_POS_SHIFT {
                1 => StepPosition::JumpStart,
                2 => StepPosition::JumpNone,
                3 => StepPosition::JumpBoth,
                _ => StepPosition::JumpEnd,
            };
            let raw = self.bezier[0] as u16;
            let count = if raw == 0 { 1 } else { raw };
            Some((count, pos))
        } else {
            None
        }
    }

    #[inline]
    pub fn set_timing(&mut self, v: Option<TransitionTiming>) {
        let code = match v {
            Some(x) => x as u32,
            None => 0,
        };
        self.flags = (self.flags & !(Self::TIMING_MODE_MASK | Self::STEP_POS_MASK))
            | (code << Self::TIMING_MODE_SHIFT);
        if !matches!(v, Some(TransitionTiming::CubicBezier | TransitionTiming::Steps)) {
            self.bezier = [0.0; 4];
        }
    }

    #[inline]
    pub fn set_timing_bezier_p1(&mut self, x1: f32, y1: f32) {
        self.flags = (self.flags & !(Self::TIMING_MODE_MASK | Self::STEP_POS_MASK))
            | ((TransitionTiming::CubicBezier as u32) << Self::TIMING_MODE_SHIFT);
        self.bezier[0] = x1;
        self.bezier[1] = y1;
    }

    #[inline]
    pub fn set_timing_bezier_p2(&mut self, x2: f32, y2: f32) {
        self.flags = (self.flags & !(Self::TIMING_MODE_MASK | Self::STEP_POS_MASK))
            | ((TransitionTiming::CubicBezier as u32) << Self::TIMING_MODE_SHIFT);
        self.bezier[2] = x2;
        self.bezier[3] = y2;
    }

    #[inline]
    pub fn set_timing_steps(&mut self, count: u16, pos: StepPosition) {
        self.flags = (self.flags & !(Self::TIMING_MODE_MASK | Self::STEP_POS_MASK))
            | ((TransitionTiming::Steps as u32) << Self::TIMING_MODE_SHIFT)
            | ((pos as u32) << Self::STEP_POS_SHIFT);
        self.bezier = [f32::from(count.max(1)), 0.0, 0.0, 0.0];
    }

    #[inline]
    pub const fn animation(&self) -> Option<AnimationPreset> {
        match (self.flags & Self::ANIMATION_MASK) >> Self::ANIMATION_SHIFT {
            1 => Some(AnimationPreset::None),
            2 => Some(AnimationPreset::Spin),
            3 => Some(AnimationPreset::Ping),
            4 => Some(AnimationPreset::Pulse),
            5 => Some(AnimationPreset::Bounce),
            6 => Some(AnimationPreset::Custom),
            _ => None,
        }
    }

    #[inline]
    pub fn set_animation(&mut self, v: Option<AnimationPreset>) {
        let code = match v {
            Some(x) => x as u32,
            None => 0,
        };
        self.flags = (self.flags & !Self::ANIMATION_MASK) | (code << Self::ANIMATION_SHIFT);
    }

    #[inline]
    pub const fn has_active_animation(&self) -> bool {
        matches!(
            self.animation(),
            Some(
                AnimationPreset::Spin
                    | AnimationPreset::Ping
                    | AnimationPreset::Pulse
                    | AnimationPreset::Bounce
                    | AnimationPreset::Custom
            )
        )
    }

    #[inline]
    pub const fn fill(&self) -> Option<SvgPaint> {
        match (self.flags & Self::FILL_MODE_MASK) >> Self::FILL_MODE_SHIFT {
            1 => Some(SvgPaint::None),
            2 => Some(SvgPaint::Inherit),
            3 => Some(SvgPaint::Current),
            4 => Some(SvgPaint::Color(self.fill_color)),
            _ => None,
        }
    }

    #[inline]
    pub fn set_fill(&mut self, v: Option<SvgPaint>) {
        let (code, col) = match v {
            None => (0, IssColor::TRANSPARENT),
            Some(SvgPaint::None) => (1, IssColor::TRANSPARENT),
            Some(SvgPaint::Inherit) => (2, IssColor::TRANSPARENT),
            Some(SvgPaint::Current) => (3, IssColor::TRANSPARENT),
            Some(SvgPaint::Color(c)) => (4, c),
        };
        self.flags = (self.flags & !Self::FILL_MODE_MASK) | (code << Self::FILL_MODE_SHIFT);
        self.fill_color = col;
    }

    #[inline]
    pub const fn stroke(&self) -> Option<SvgPaint> {
        match (self.flags & Self::STROKE_MODE_MASK) >> Self::STROKE_MODE_SHIFT {
            1 => Some(SvgPaint::None),
            2 => Some(SvgPaint::Inherit),
            3 => Some(SvgPaint::Current),
            4 => Some(SvgPaint::Color(self.stroke_color)),
            _ => None,
        }
    }

    #[inline]
    pub fn set_stroke(&mut self, v: Option<SvgPaint>) {
        let (code, col) = match v {
            None => (0, IssColor::TRANSPARENT),
            Some(SvgPaint::None) => (1, IssColor::TRANSPARENT),
            Some(SvgPaint::Inherit) => (2, IssColor::TRANSPARENT),
            Some(SvgPaint::Current) => (3, IssColor::TRANSPARENT),
            Some(SvgPaint::Color(c)) => (4, c),
        };
        self.flags = (self.flags & !Self::STROKE_MODE_MASK) | (code << Self::STROKE_MODE_SHIFT);
        self.stroke_color = col;
    }

    #[inline]
    pub const fn stroke_width(&self) -> Option<f32> {
        if (self.flags & Self::HAS_STROKE_WIDTH) != 0 {
            Some(self.stroke_width)
        } else {
            None
        }
    }

    #[inline]
    pub const fn stroke_width_is_px(&self) -> bool {
        (self.flags & Self::STROKE_WIDTH_IS_PX) != 0
    }

    #[inline]
    pub fn set_stroke_width(&mut self, val: f32, is_px: bool) {
        self.flags |= Self::HAS_STROKE_WIDTH;
        if is_px {
            self.flags |= Self::STROKE_WIDTH_IS_PX;
        } else {
            self.flags &= !Self::STROKE_WIDTH_IS_PX;
        }
        self.stroke_width = val.max(0.0);
    }

    #[inline]
    pub const fn forced_color_adjust(&self) -> Option<ForcedColorAdjust> {
        match (self.flags & Self::FORCED_COLOR_MASK) >> Self::FORCED_COLOR_SHIFT {
            1 => Some(ForcedColorAdjust::Auto),
            2 => Some(ForcedColorAdjust::None),
            _ => None,
        }
    }

    #[inline]
    pub fn set_forced_color_adjust(&mut self, v: Option<ForcedColorAdjust>) {
        let code = match v {
            Some(x) => x as u32,
            None => 0,
        };
        self.flags =
            (self.flags & !Self::FORCED_COLOR_MASK) | (code << Self::FORCED_COLOR_SHIFT);
    }

    #[inline]
    pub const fn sr_only_opt(&self) -> Option<bool> {
        match (self.flags & Self::SR_ONLY_MASK) >> Self::SR_ONLY_SHIFT {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        }
    }

    #[inline]
    pub const fn is_sr_only(&self) -> bool {
        ((self.flags & Self::SR_ONLY_MASK) >> Self::SR_ONLY_SHIFT) == 1
    }

    #[inline]
    pub const fn is_not_sr_only(&self) -> bool {
        ((self.flags & Self::SR_ONLY_MASK) >> Self::SR_ONLY_SHIFT) == 2
    }

    #[inline]
    pub fn set_sr_only(&mut self, v: Option<bool>) {
        let code = match v {
            None => 0,
            Some(true) => 1,
            Some(false) => 2,
        };
        self.flags = (self.flags & !Self::SR_ONLY_MASK) | (code << Self::SR_ONLY_SHIFT);
    }

    pub(crate) fn overlay_from(&mut self, src: &Self) {
        if *self == Self::EMPTY {
            *self = *src;
            return;
        }
        if let Some(v) = src.transition_property() {
            self.set_transition_property(Some(v));
        }
        if let Some(v) = src.transition_behavior() {
            self.set_transition_behavior(Some(v));
        }
        match src.duration_mode() {
            1 => self.set_duration_ms(src.duration_ms),
            2 => self.set_duration_initial(),
            3 => self.set_duration_custom(),
            _ => {}
        }
        match src.delay_mode() {
            1 => self.set_delay_ms(src.delay_ms),
            2 => self.set_delay_custom(),
            _ => {}
        }
        if let Some(t) = src.timing() {
            self.flags = (self.flags & !(Self::TIMING_MODE_MASK | Self::STEP_POS_MASK))
                | (src.flags & (Self::TIMING_MODE_MASK | Self::STEP_POS_MASK));
            if matches!(t, TransitionTiming::CubicBezier | TransitionTiming::Steps) {
                self.bezier = src.bezier;
            } else {
                self.bezier = [0.0; 4];
            }
        }
        if let Some(v) = src.animation() {
            self.set_animation(Some(v));
        }
        if let Some(v) = src.fill() {
            self.set_fill(Some(v));
        }
        if let Some(v) = src.stroke() {
            self.set_stroke(Some(v));
        }
        if (src.flags & Self::HAS_STROKE_WIDTH) != 0 {
            self.set_stroke_width(src.stroke_width, src.stroke_width_is_px());
        }
        if let Some(v) = src.forced_color_adjust() {
            self.set_forced_color_adjust(Some(v));
        }
        if let Some(v) = src.sr_only_opt() {
            self.set_sr_only(Some(v));
        }
    }
}
