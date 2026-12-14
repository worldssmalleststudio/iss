//! Live interactive Rust Iced + ISS demo state machine and views.

pub mod concepts;
pub mod guides;
pub mod landing;
pub mod utilities;

use iced::{Element, Theme};
use iss::IssColor;

pub type UiElement<'a> = Element<'a, Msg, Theme, iced_tiny_skia::Renderer>;

pub const STAGE_BG: IssColor = IssColor::from_hex_u32(0x111018);

#[derive(Debug, Clone)]
pub enum Msg {
    // Landing v0.4 real showcase demos
    SoftStaticTogglePlay,
    SoftStaticToggleLike,
    SoftStaticStep(f32),
    NotifDeckShuffle,
    NotifDeckToggleExpand,
    GlassPassSetBlur(u32),
    ReleasesPublish,
    ReleasesCancel,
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
}

pub enum DemoState {
    // 5 real v0.4 landing-page showcase demos
    LandingSoftStatic(landing::SoftStaticDemo),
    LandingNotifDeck(landing::NotifDeckDemo),
    LandingGlassPass(landing::GlassPassDemo),
    LandingReleasesPanel(landing::ReleasesPanelDemo),
    LandingKibbyReview(landing::KibbyReviewDemo),
    // 12 active docs demos
    VaultCard(guides::VaultState),
    NativeTw(guides::NativeTwState),
    ConceptsStates(concepts::StatesDemo),
    ConceptsDarkMode(concepts::DarkModeDemo),
    ConceptsThemeVars(concepts::ThemeVarsDemo),
    UtilCursor,
    UtilOpacity(usize),
    UtilBackdropBlur(usize),
    UtilBoxShadow(usize),
    UtilScale(usize),
    UtilRotate(usize),
    UtilBgColor(usize),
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
            "util-cursor" => Some(Self::UtilCursor),
            "util-opacity" => Some(Self::UtilOpacity(3)),
            "util-backdrop-blur" => Some(Self::UtilBackdropBlur(3)),
            "util-box-shadow" => Some(Self::UtilBoxShadow(2)),
            "util-scale" => Some(Self::UtilScale(2)),
            "util-rotate" => Some(Self::UtilRotate(1)),
            "util-background-color" => Some(Self::UtilBgColor(0)),
            _ => None,
        }
    }

    pub fn canvas_bg(&self) -> IssColor {
        match self {
            Self::LandingSoftStatic(s) => s.look.ground_color(),
            Self::LandingNotifDeck(s) => s.look.ground_color(),
            Self::LandingGlassPass(s) => s.look.ground_color(),
            Self::LandingReleasesPanel(s) => s.look.ground_color(),
            Self::LandingKibbyReview(s) => s.look.ground_color(),
            _ => STAGE_BG,
        }
    }

    /// Switches the live look (`0..=4`: Daylight Glass, Midnight, WSS Carbon, Swiss Vermilion, Archival Paper).
    pub fn set_look(&mut self, look_idx: u32) -> bool {
        let next = landing::LandingLook::from_index(look_idx);
        match self {
            Self::LandingSoftStatic(s) if s.look != next => {
                s.look = next;
                true
            }
            Self::LandingNotifDeck(s) if s.look != next => {
                s.look = next;
                true
            }
            Self::LandingGlassPass(s) if s.look != next => {
                s.look = next;
                true
            }
            Self::LandingReleasesPanel(s) if s.look != next => {
                s.look = next;
                true
            }
            Self::LandingKibbyReview(s) if s.look != next => {
                s.look = next;
                true
            }
            _ => false,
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
            _ => (false, false),
        }
    }

    /// Returns the most recent `iss::parse_classes` diagnostic message (empty when valid).
    pub fn tw_diagnostic(&self) -> &str {
        match self {
            Self::LandingSoftStatic(s) => &s.diagnostic,
            Self::LandingKibbyReview(s) => &s.diagnostic,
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
            _ => 0,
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
                    let look = landing::LandingLook::from_index(b - 1);
                    let diff = s.look != look;
                    s.look = look;
                    diff
                } else {
                    false
                };
                changed_mask || changed_look
            }
            Self::LandingNotifDeck(s) => {
                let next_exp = (a & 1) != 0;
                let next_front = (b as usize) % 3;
                let changed = s.expanded != next_exp || s.front_idx != next_front;
                s.expanded = next_exp;
                s.front_idx = next_front;
                changed
            }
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
                let look = landing::LandingLook::from_index(a);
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

    pub fn needs_tick(&self) -> bool {
        matches!(self, Self::LandingSoftStatic(s) if s.playing)
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        match self {
            Self::LandingSoftStatic(s) => s.tick(dt_ms),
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
            Self::UtilCursor => {}
            Self::UtilOpacity(idx)
            | Self::UtilBackdropBlur(idx)
            | Self::UtilBoxShadow(idx)
            | Self::UtilScale(idx)
            | Self::UtilRotate(idx)
            | Self::UtilBgColor(idx) => {
                if let Msg::SelectUtilPreset(n) = msg {
                    *idx = n;
                }
            }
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
            Self::UtilCursor => utilities::view_cursor(),
            Self::UtilOpacity(idx) => utilities::view_opacity(*idx),
            Self::UtilBackdropBlur(idx) => utilities::view_backdrop_blur(*idx),
            Self::UtilBoxShadow(idx) => utilities::view_box_shadow(*idx),
            Self::UtilScale(idx) => utilities::view_scale(*idx),
            Self::UtilRotate(idx) => utilities::view_rotate(*idx),
            Self::UtilBgColor(idx) => utilities::view_bg_color(*idx),
        }
    }
}
