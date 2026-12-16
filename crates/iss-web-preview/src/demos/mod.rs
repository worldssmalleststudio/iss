//! Live interactive Rust Iced + ISS demo state machine and views.

pub mod concepts;
pub mod guides;
pub mod landing;
pub mod utilities;
pub mod util_preset;
pub mod utilities_interactive;
pub mod widgets;

use std::sync::Arc;

use iced::{Element, Theme};
use iss::{dark_scope, light_scope, theme, theme_provider, IssColor, IssTheme};

pub use landing::LandingLook;

pub type UiElement<'a> = Element<'a, Msg, Theme, iced_tiny_skia::Renderer>;

/// Daylight docs stage canvas (`#F1F5F9`).
pub const DOCS_STAGE_DAYLIGHT: IssColor = IssColor::from_hex_u32(0xF1F5F9);
/// Obsidian docs stage canvas (`#10131A`).
pub const DOCS_STAGE_OBSIDIAN: IssColor = IssColor::from_hex_u32(0x10131A);

/// Returns the docs stage canvas background color matching `--iss-stage-bg` for each of the 5 looks.
pub fn docs_stage_bg(look: LandingLook) -> IssColor {
    match look {
        LandingLook::Daylight => DOCS_STAGE_DAYLIGHT,
        LandingLook::Midnight => DOCS_STAGE_OBSIDIAN,
        LandingLook::Carbon => IssColor::from_hex_u32(0x111113),
        LandingLook::Swiss => IssColor::from_hex_u32(0xFFFFFF),
        LandingLook::Paper => IssColor::from_hex_u32(0xEEE8DB),
    }
}

/// Returns the `@theme` CSS token set for docs WASM demos across all 5 looks.
pub fn docs_look_theme(look: LandingLook) -> Arc<IssTheme> {
    static DOCS_THEMES: [std::sync::OnceLock<Arc<IssTheme>>; 5] = [
        std::sync::OnceLock::new(),
        std::sync::OnceLock::new(),
        std::sync::OnceLock::new(),
        std::sync::OnceLock::new(),
        std::sync::OnceLock::new(),
    ];
    let idx = (look as usize).min(4);
    Arc::clone(DOCS_THEMES[idx].get_or_init(|| {
        let t = match look {
        LandingLook::Daylight => theme!(
            r#"@theme {
                --color-stage: #f1f5f9;
                --color-card: #ffffff;
                --color-surface: #f6f8fb;
                --color-subtle: #eef2f7;
                --color-ink: #111622;
                --color-ink-2: #475166;
                --color-mono: #5b667d;
                --color-accent: #1e78b8;
                --color-accent-hi: #1e78b8;
                --color-on-accent: #ffffff;
                --color-warm: #b4620e;
                --color-line: #111622;
            }"#
        ),
        LandingLook::Midnight => theme!(
            r#"@theme {
                --color-stage: #10131a;
                --color-card: #171b24;
                --color-surface: #1f2430;
                --color-subtle: #232938;
                --color-ink: #f0f3f9;
                --color-ink-2: #9aa5ba;
                --color-mono: #8893a8;
                --color-accent: #2580c2;
                --color-accent-hi: #6cb8eb;
                --color-on-accent: #ffffff;
                --color-warm: #e5a85c;
                --color-line: #ffffff;
            }"#
        ),
        LandingLook::Carbon => theme!(
            r#"@theme {
                --color-stage: #111113;
                --color-card: #18181b;
                --color-surface: #222227;
                --color-subtle: #29292f;
                --color-ink: #f4f4f6;
                --color-ink-2: #b4b4bc;
                --color-mono: #858590;
                --color-accent: #f5e027;
                --color-accent-hi: #f5e027;
                --color-on-accent: #111113;
                --color-warm: #e5a85c;
                --color-line: #ffffff;
            }"#
        ),
        LandingLook::Swiss => theme!(
            r#"@theme {
                --color-stage: #ffffff;
                --color-card: #fafafa;
                --color-surface: #f2f2f0;
                --color-subtle: #ebebea;
                --color-ink: #111111;
                --color-ink-2: #444444;
                --color-mono: #666666;
                --color-accent: #d63a24;
                --color-accent-hi: #d63a24;
                --color-on-accent: #ffffff;
                --color-warm: #b4620e;
                --color-line: #111111;
            }"#
        ),
        LandingLook::Paper => theme!(
            r#"@theme {
                --color-stage: #eee8db;
                --color-card: #faf6ec;
                --color-surface: #f2ead9;
                --color-subtle: #e6ddcb;
                --color-ink: #261e16;
                --color-ink-2: #544638;
                --color-mono: #7d6d5c;
                --color-accent: #b45309;
                --color-accent-hi: #b45309;
                --color-on-accent: #fff9f0;
                --color-warm: #1e78b8;
                --color-line: #261e16;
            }"#
        ),
        };
        Arc::new(t)
    }))
}

/// Wraps a docs demo subtree in the active look's `@theme` provider and dark/light scope.
pub fn wrap_docs_look<'a>(look: LandingLook, child: UiElement<'a>) -> UiElement<'a> {
    let themed = theme_provider(docs_look_theme(look), child);
    if look.is_dark() {
        dark_scope(themed)
    } else {
        light_scope(themed)
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    // Landing v0.3 real showcase demos
    SoftStaticTogglePlay,
    SoftStaticToggleLike,
    SoftStaticStep(f32),
    SoftStaticSeek(f32),
    NotifDeckClickCard(usize),
    NotifDeckToggleExpand,
    GlassPassSetBlur(u32),
    GlassPassSetBlurNorm(f32),
    GlassPassNudgeBlur(i32),
    GlassPassPointerMove(f32, f32),
    GlassPassPointerLeave,
    ReleasesPublish,
    ReleasesCancel,
    ReleasesXrayHover(Option<(usize, iced::Rectangle, iced::Size)>),
    KibbyReviewAccept,
    KibbyReviewLater,
    // Getting Started: Vault
    ToggleVaultLock,
    // Guide: Native .tw()
    IncrementClicks,
    ToggleNativeCheck(bool),
    UpdateNativeInput(String),
    // Core Concepts
    StatePrimaryClick,
    ToggleFocusDemo,
    ToggleDarkScope,
    SetThemeSwatch(usize),
    // Utilities
    SelectUtilPreset(usize),
    TouchActionPress(usize, widgets::DragPoint),
    TouchActionDrag(usize, widgets::DragPoint),
    TouchActionRelease(usize, widgets::DragPoint),
    PointerEventsUnderlyingClick,
    PointerEventsShieldBlocked,
    UserSelectNonePress,
    UserSelectTextPress(widgets::DragPoint),
    UserSelectTextDrag(widgets::DragPoint),
    UserSelectAllToggle,
    ResizePress(widgets::DragPoint),
    ResizeDrag(widgets::DragPoint),
    ResizeRelease,
    ResizeReset,
    SnapSetAlign(usize),
    SnapStep(i32),
    SnapPress(widgets::DragPoint),
    SnapDrag(widgets::DragPoint),
    SnapRelease(widgets::DragPoint),
    SnapWheel(f32, f32),
    TransitionToggleState,
    TransitionHoverMove(f32, f32),
    TransitionHoverLeave,
    AnimationTogglePlay,
    AccentToggleSync(bool),
    AccentToggleCache(bool),
    AccentSelectRadio(usize),
    AccentSlide(f32),
}

pub enum DemoState {
    // 5 real v0.3 landing-page showcase demos
    LandingSoftStatic(landing::SoftStaticDemo),
    LandingNotifDeck(landing::NotifDeckDemo),
    LandingGlassPass(landing::GlassPassDemo),
    LandingReleasesPanel(landing::ReleasesPanelDemo),
    LandingKibbyReview(landing::KibbyReviewDemo),
    // 21 active docs demos (all wired to live set_look(0..=4))
    VaultCard(guides::VaultState),
    NativeTw(guides::NativeTwState),
    ConceptsStates(concepts::StatesDemo),
    ConceptsDarkMode(concepts::DarkModeDemo),
    ConceptsThemeVars(concepts::ThemeVarsDemo),
    UtilCursor(LandingLook),
    UtilOpacity(usize, LandingLook),
    UtilBackdropBlur(usize, LandingLook),
    UtilBoxShadow(usize, LandingLook),
    UtilBorderRadius(usize, LandingLook),
    UtilScale(usize, LandingLook),
    UtilRotate(usize, LandingLook),
    UtilBgColor(usize, LandingLook),
    UtilTouchAction(utilities_interactive::UtilTouchActionDemo),
    UtilPointerEvents(utilities_interactive::UtilPointerEventsDemo),
    UtilUserSelect(utilities_interactive::UtilUserSelectDemo),
    UtilResize(utilities_interactive::UtilResizeDemo),
    UtilScrollSnapType(utilities_interactive::UtilScrollSnapTypeDemo),
    UtilTransitionProperty(Box<utilities_interactive::UtilTransitionPropertyDemo>),
    UtilAnimation(utilities_interactive::UtilAnimationDemo),
    UtilAccentColor(utilities_interactive::UtilAccentColorDemo),
    /// Universal live preset stage for every utility page without a bespoke demo.
    UtilPreset(Box<util_preset::UtilPresetDemo>),
}

impl DemoState {
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "landing-soft-static" => Some(Self::LandingSoftStatic(landing::SoftStaticDemo::default())),
            "landing-notif-deck" => Some(Self::LandingNotifDeck(landing::NotifDeckDemo::default())),
            "landing-glass-pass" => Some(Self::LandingGlassPass(landing::GlassPassDemo::default())),
            "landing-releases-panel" => {
                Some(Self::LandingReleasesPanel(landing::ReleasesPanelDemo::default()))
            }
            "landing-kibby-review" => {
                Some(Self::LandingKibbyReview(landing::KibbyReviewDemo::default()))
            }
            "vault-card" => Some(Self::VaultCard(guides::VaultState::default())),
            "guide-native-tw" => Some(Self::NativeTw(guides::NativeTwState::default())),
            "concepts-states" => Some(Self::ConceptsStates(concepts::StatesDemo::default())),
            "concepts-dark-mode" => Some(Self::ConceptsDarkMode(concepts::DarkModeDemo::default())),
            "concepts-theme-vars" => {
                Some(Self::ConceptsThemeVars(concepts::ThemeVarsDemo::default()))
            }
            "util-cursor" => Some(Self::UtilCursor(LandingLook::default())),
            "util-opacity" => Some(Self::UtilOpacity(2, LandingLook::default())),
            "util-backdrop-blur" => Some(Self::UtilBackdropBlur(3, LandingLook::default())),
            "util-box-shadow" => Some(Self::UtilBoxShadow(2, LandingLook::default())),
            "util-border-radius" => Some(Self::UtilBorderRadius(2, LandingLook::default())),
            "util-scale" => Some(Self::UtilScale(2, LandingLook::default())),
            "util-rotate" => Some(Self::UtilRotate(2, LandingLook::default())),
            "util-background-color" => Some(Self::UtilBgColor(0, LandingLook::default())),
            "util-touch-action" => Some(Self::UtilTouchAction(
                utilities_interactive::UtilTouchActionDemo::default(),
            )),
            "util-pointer-events" => Some(Self::UtilPointerEvents(
                utilities_interactive::UtilPointerEventsDemo::default(),
            )),
            "util-user-select" => Some(Self::UtilUserSelect(
                utilities_interactive::UtilUserSelectDemo::default(),
            )),
            "util-resize" => Some(Self::UtilResize(
                utilities_interactive::UtilResizeDemo::default(),
            )),
            "util-scroll-snap-type" => Some(Self::UtilScrollSnapType(
                utilities_interactive::UtilScrollSnapTypeDemo::default(),
            )),
            "util-transition-property" => Some(Self::UtilTransitionProperty(Box::default())),
            "util-animation" => Some(Self::UtilAnimation(
                utilities_interactive::UtilAnimationDemo::default(),
            )),
            "util-preset" => Some(Self::UtilPreset(Box::default())),
            "util-accent-color" => Some(Self::UtilAccentColor(
                utilities_interactive::UtilAccentColorDemo::default(),
            )),
            _ => None,
        }
    }

    pub fn is_dark(&self) -> bool {
        match self {
            Self::LandingSoftStatic(s) => s.look.is_dark(),
            Self::LandingNotifDeck(s) => s.look.is_dark(),
            Self::LandingGlassPass(s) => s.look.is_dark(),
            Self::LandingReleasesPanel(s) => s.look.is_dark(),
            Self::LandingKibbyReview(s) => s.look.is_dark(),
            Self::VaultCard(s) => s.look.is_dark(),
            Self::NativeTw(s) => s.look.is_dark(),
            Self::ConceptsStates(s) => s.look.is_dark(),
            Self::ConceptsDarkMode(s) => s.look.is_dark(),
            Self::ConceptsThemeVars(s) => s.look.is_dark(),
            Self::UtilCursor(l)
            | Self::UtilOpacity(_, l)
            | Self::UtilBackdropBlur(_, l)
            | Self::UtilBoxShadow(_, l)
            | Self::UtilBorderRadius(_, l)
            | Self::UtilScale(_, l)
            | Self::UtilRotate(_, l)
            | Self::UtilBgColor(_, l) => l.is_dark(),
            Self::UtilTouchAction(s) => s.look.is_dark(),
            Self::UtilPointerEvents(s) => s.look.is_dark(),
            Self::UtilUserSelect(s) => s.look.is_dark(),
            Self::UtilResize(s) => s.look.is_dark(),
            Self::UtilScrollSnapType(s) => s.look.is_dark(),
            Self::UtilTransitionProperty(s) => s.look.is_dark(),
            Self::UtilAnimation(s) => s.look.is_dark(),
            Self::UtilAccentColor(s) => s.look.is_dark(),
            Self::UtilPreset(s) => s.look.is_dark(),
        }
    }

    pub fn canvas_bg(&self) -> IssColor {
        match self {
            Self::LandingSoftStatic(s) => s.look.ground_color(),
            Self::LandingNotifDeck(s) => s.look.ground_color(),
            Self::LandingGlassPass(s) => s.look.ground_color(),
            Self::LandingReleasesPanel(s) => s.look.ground_color(),
            Self::LandingKibbyReview(s) => s.look.ground_color(),
            Self::VaultCard(s) => docs_stage_bg(s.look),
            Self::NativeTw(s) => docs_stage_bg(s.look),
            Self::ConceptsStates(s) => docs_stage_bg(s.look),
            Self::ConceptsDarkMode(s) => docs_stage_bg(s.look),
            Self::ConceptsThemeVars(s) => docs_stage_bg(s.look),
            Self::UtilCursor(l)
            | Self::UtilOpacity(_, l)
            | Self::UtilBackdropBlur(_, l)
            | Self::UtilBoxShadow(_, l)
            | Self::UtilBorderRadius(_, l)
            | Self::UtilScale(_, l)
            | Self::UtilRotate(_, l)
            | Self::UtilBgColor(_, l) => docs_stage_bg(*l),
            Self::UtilTouchAction(s) => docs_stage_bg(s.look),
            Self::UtilPointerEvents(s) => docs_stage_bg(s.look),
            Self::UtilUserSelect(s) => docs_stage_bg(s.look),
            Self::UtilResize(s) => docs_stage_bg(s.look),
            Self::UtilScrollSnapType(s) => docs_stage_bg(s.look),
            Self::UtilTransitionProperty(s) => docs_stage_bg(s.look),
            Self::UtilAnimation(s) => docs_stage_bg(s.look),
            Self::UtilAccentColor(s) => docs_stage_bg(s.look),
            Self::UtilPreset(s) => docs_stage_bg(s.look),
        }
    }

    /// Switches the live look (`0..=4`: Daylight Glass, Midnight, WSS Carbon, Swiss Vermilion, Archival Paper).
    pub fn set_look(&mut self, look_idx: u32) -> bool {
        let next = LandingLook::from_index(look_idx);
        let slot = match self {
            Self::LandingSoftStatic(s) => &mut s.look,
            Self::LandingNotifDeck(s) => &mut s.look,
            Self::LandingGlassPass(s) => &mut s.look,
            Self::LandingReleasesPanel(s) => &mut s.look,
            Self::LandingKibbyReview(s) => &mut s.look,
            Self::VaultCard(s) => &mut s.look,
            Self::NativeTw(s) => &mut s.look,
            Self::ConceptsStates(s) => &mut s.look,
            Self::ConceptsDarkMode(s) => &mut s.look,
            Self::ConceptsThemeVars(s) => &mut s.look,
            Self::UtilCursor(l)
            | Self::UtilOpacity(_, l)
            | Self::UtilBackdropBlur(_, l)
            | Self::UtilBoxShadow(_, l)
            | Self::UtilBorderRadius(_, l)
            | Self::UtilScale(_, l)
            | Self::UtilRotate(_, l)
            | Self::UtilBgColor(_, l) => l,
            Self::UtilTouchAction(s) => &mut s.look,
            Self::UtilPointerEvents(s) => &mut s.look,
            Self::UtilUserSelect(s) => &mut s.look,
            Self::UtilResize(s) => &mut s.look,
            Self::UtilScrollSnapType(s) => &mut s.look,
            Self::UtilTransitionProperty(s) => &mut s.look,
            Self::UtilAnimation(s) => &mut s.look,
            Self::UtilAccentColor(s) => &mut s.look,
            Self::UtilPreset(s) => &mut s.look,
        };
        if *slot != next {
            *slot = next;
            true
        } else {
            false
        }
    }

    /// Applies a live `tw!()` class string override to Soft Static or Kibby review card.
    pub fn set_tw_classes(&mut self, classes: &str) -> (bool, bool) {
        match self {
            Self::LandingSoftStatic(s) => {
                let ok = s.set_tw_classes(classes);
                (ok, true)
            }
            Self::LandingKibbyReview(s) => {
                let ok = s.set_tw_classes(classes);
                (ok, true)
            }
            Self::UtilPreset(s) => {
                let ok = s.set_spec(classes);
                (ok, true)
            }
            _ => (false, false),
        }
    }

    /// Returns the most recent `iss::parse_classes` diagnostic message (empty when valid).
    pub fn tw_diagnostic(&self) -> &str {
        match self {
            Self::LandingSoftStatic(s) => &s.diagnostic,
            Self::LandingKibbyReview(s) => &s.diagnostic,
            Self::UtilPreset(s) => s.diagnostic(),
            _ => "",
        }
    }

    /// Updates the live backdrop-blur pixel radius (`0..=32`) on `landing-glass-pass`.
    pub fn set_blur_px(&mut self, blur_px: u32) -> bool {
        let clamped = blur_px.min(32);
        match self {
            Self::LandingGlassPass(s) if s.blur_px != clamped => {
                s.blur_px = clamped;
                true
            }
            _ => false,
        }
    }

    pub fn state_mask(&self) -> u32 {
        match self {
            Self::LandingSoftStatic(s) => {
                s.toggle_mask
                    | if s.playing { 1 << 8 } else { 0 }
                    | if s.liked { 1 << 9 } else { 0 }
            }
            Self::LandingNotifDeck(s) => s.state_mask(),
            Self::LandingGlassPass(s) => s.blur_px,
            Self::LandingReleasesPanel(s) => s.state_mask(),
            Self::LandingKibbyReview(s) => s.state_mask(),
            Self::VaultCard(s) => u32::from(s.unlocked),
            Self::NativeTw(s) => (s.clicks & 0xff) | if s.checked { 1 << 8 } else { 0 },
            Self::ConceptsStates(s) => (s.clicks & 0xff) | if s.focused { 1 << 8 } else { 0 },
            Self::ConceptsDarkMode(s) => u32::from(s.swapped),
            Self::ConceptsThemeVars(s) => s.swatch as u32,
            Self::UtilCursor(_) => 0,
            Self::UtilOpacity(idx, _)
            | Self::UtilBackdropBlur(idx, _)
            | Self::UtilBoxShadow(idx, _)
            | Self::UtilBorderRadius(idx, _)
            | Self::UtilScale(idx, _)
            | Self::UtilRotate(idx, _)
            | Self::UtilBgColor(idx, _) => *idx as u32,
            Self::UtilTouchAction(s) => s.state_mask(),
            Self::UtilPointerEvents(s) => s.state_mask(),
            Self::UtilUserSelect(s) => s.state_mask(),
            Self::UtilResize(s) => s.state_mask(),
            Self::UtilScrollSnapType(s) => s.state_mask(),
            Self::UtilTransitionProperty(s) => s.state_mask(),
            Self::UtilAnimation(s) => s.state_mask(),
            Self::UtilAccentColor(s) => s.state_mask(),
            Self::UtilPreset(s) => s.state_mask(),
        }
    }

    pub fn set_params(&mut self, a: u32, b: u32) -> bool {
        match self {
            Self::LandingSoftStatic(s) => {
                let next = a & landing::HERO_TOK_ALL;
                let changed_mask = s.toggle_mask != next || s.custom_style.is_some();
                s.toggle_mask = next;
                s.custom_style = None;
                let changed_look = if b > 0 {
                    let look = LandingLook::from_index(b - 1);
                    let diff = s.look != look;
                    s.look = look;
                    diff
                } else {
                    false
                };
                changed_mask || changed_look
            }
            Self::LandingNotifDeck(s) => s.set_params(a, b),
            Self::LandingGlassPass(s) => {
                let next = a.min(32);
                if s.blur_px != next {
                    s.blur_px = next;
                    true
                } else {
                    false
                }
            }
            Self::LandingReleasesPanel(s) => {
                let next = (a & 1) != 0;
                if s.published != next {
                    s.published = next;
                    true
                } else {
                    false
                }
            }
            Self::LandingKibbyReview(s) => {
                let look = LandingLook::from_index(a);
                if s.look != look {
                    s.look = look;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    pub fn handle_tab(&mut self, _shift: bool) -> bool {
        false
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) {
        match self {
            Self::LandingSoftStatic(s) => s.set_reduced_motion(reduced),
            Self::LandingNotifDeck(s) => s.set_reduced_motion(reduced),
            Self::LandingGlassPass(s) => s.set_reduced_motion(reduced),
            Self::LandingReleasesPanel(s) => s.set_reduced_motion(reduced),
            Self::LandingKibbyReview(s) => s.set_reduced_motion(reduced),
            Self::UtilTouchAction(s) => s.set_reduced_motion(reduced),
            Self::UtilPointerEvents(s) => s.set_reduced_motion(reduced),
            Self::UtilScrollSnapType(s) => s.set_reduced_motion(reduced),
            Self::UtilTransitionProperty(s) => s.set_reduced_motion(reduced),
            Self::UtilAnimation(s) => s.set_reduced_motion(reduced),
            _ => {}
        }
    }

    pub fn has_active_motion(&self) -> bool {
        match self {
            Self::LandingSoftStatic(s) => s.has_active_motion(),
            Self::LandingNotifDeck(s) => s.has_active_motion(),
            Self::LandingGlassPass(s) => s.has_active_motion(),
            Self::LandingReleasesPanel(s) => s.has_active_motion(),
            Self::LandingKibbyReview(s) => s.has_active_motion(),
            Self::UtilTouchAction(s) => s.has_active_motion(),
            Self::UtilPointerEvents(s) => s.has_active_motion(),
            Self::UtilScrollSnapType(s) => s.has_active_motion(),
            Self::UtilTransitionProperty(s) => s.has_active_motion(),
            Self::UtilAnimation(s) => s.has_active_motion(),
            _ => false,
        }
    }

    pub fn next_slow_tick_ms(&self) -> Option<u32> {
        match self {
            Self::LandingSoftStatic(s) => s.next_slow_tick_ms(),
            Self::LandingKibbyReview(s) => s.next_slow_tick_ms(),
            _ => None,
        }
    }

    pub fn needs_tick(&self) -> bool {
        self.has_active_motion() || self.next_slow_tick_ms().is_some()
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        match self {
            Self::LandingSoftStatic(s) => s.tick(dt_ms),
            Self::LandingNotifDeck(s) => s.tick(dt_ms),
            Self::LandingGlassPass(s) => s.tick(dt_ms),
            Self::LandingReleasesPanel(s) => s.tick(dt_ms),
            Self::LandingKibbyReview(s) => s.tick(dt_ms),
            Self::UtilTouchAction(s) => s.tick(dt_ms),
            Self::UtilPointerEvents(s) => s.tick(dt_ms),
            Self::UtilScrollSnapType(s) => s.tick(dt_ms),
            Self::UtilTransitionProperty(s) => s.tick(dt_ms),
            Self::UtilAnimation(s) => s.tick(dt_ms),
            _ => false,
        }
    }

    pub fn update(&mut self, msg: Msg) {
        match self {
            Self::LandingSoftStatic(s) => s.update(msg),
            Self::LandingNotifDeck(s) => s.update(msg),
            Self::LandingGlassPass(s) => s.update(msg),
            Self::LandingReleasesPanel(s) => s.update(msg),
            Self::LandingKibbyReview(s) => s.update(msg),
            Self::VaultCard(s) => s.update(msg),
            Self::NativeTw(s) => s.update(msg),
            Self::ConceptsStates(s) => s.update(msg),
            Self::ConceptsDarkMode(s) => s.update(msg),
            Self::ConceptsThemeVars(s) => s.update(msg),
            Self::UtilCursor(_) => {}
            Self::UtilOpacity(idx, _)
            | Self::UtilBackdropBlur(idx, _)
            | Self::UtilBoxShadow(idx, _)
            | Self::UtilBorderRadius(idx, _)
            | Self::UtilScale(idx, _)
            | Self::UtilRotate(idx, _)
            | Self::UtilBgColor(idx, _) => {
                if let Msg::SelectUtilPreset(n) = msg {
                    *idx = n;
                }
            }
            Self::UtilTouchAction(s) => s.update(msg),
            Self::UtilPointerEvents(s) => s.update(msg),
            Self::UtilUserSelect(s) => s.update(msg),
            Self::UtilResize(s) => s.update(msg),
            Self::UtilScrollSnapType(s) => s.update(msg),
            Self::UtilTransitionProperty(s) => s.update(msg),
            Self::UtilAnimation(s) => s.update(msg),
            Self::UtilAccentColor(s) => s.update(msg),
            Self::UtilPreset(s) => s.update(msg),
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        match self {
            Self::LandingSoftStatic(s) => s.view(),
            Self::LandingNotifDeck(s) => s.view(),
            Self::LandingGlassPass(s) => s.view(),
            Self::LandingReleasesPanel(s) => s.view(),
            Self::LandingKibbyReview(s) => s.view(),
            Self::VaultCard(s) => s.view(),
            Self::NativeTw(s) => s.view(),
            Self::ConceptsStates(s) => s.view(),
            Self::ConceptsDarkMode(s) => s.view(),
            Self::ConceptsThemeVars(s) => s.view(),
            Self::UtilCursor(look) => utilities::view_cursor(*look),
            Self::UtilOpacity(idx, look) => utilities::view_opacity(*idx, *look),
            Self::UtilBackdropBlur(idx, look) => utilities::view_backdrop_blur(*idx, *look),
            Self::UtilBoxShadow(idx, look) => utilities::view_box_shadow(*idx, *look),
            Self::UtilBorderRadius(idx, look) => utilities::view_border_radius(*idx, *look),
            Self::UtilScale(idx, look) => utilities::view_scale(*idx, *look),
            Self::UtilRotate(idx, look) => utilities::view_rotate(*idx, *look),
            Self::UtilBgColor(idx, look) => utilities::view_bg_color(*idx, *look),
            Self::UtilTouchAction(s) => s.view(),
            Self::UtilPointerEvents(s) => s.view(),
            Self::UtilUserSelect(s) => s.view(),
            Self::UtilResize(s) => s.view(),
            Self::UtilScrollSnapType(s) => s.view(),
            Self::UtilTransitionProperty(s) => s.view(),
            Self::UtilAnimation(s) => s.view(),
            Self::UtilAccentColor(s) => s.view(),
            Self::UtilPreset(s) => s.view(),
        }
    }
}
