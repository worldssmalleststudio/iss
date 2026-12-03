//! Live interactive Rust Iced + ISS demo state machine and views.

pub mod concepts;
pub mod guides;
pub mod hero;
pub mod landing;
pub mod utilities;

use iced::{Element, Theme};
use iss::IssColor;

pub type UiElement<'a> = Element<'a, Msg, Theme, iced_tiny_skia::Renderer>;

pub const HERO_BG: IssColor = IssColor::from_hex_u32(0x111113);
pub const STAGE_BG: IssColor = IssColor::from_hex_u32(0x111113);

#[derive(Debug, Clone)]
pub enum Msg {
    // Hero: Now Playing
    PrevTrack,
    TogglePlay,
    NextTrack,
    SeekTrack(f32),
    // Hero: Command Bar
    SelectCommand(usize),
    CycleCommandFilter,
    // Hero: Audio Mixer
    SetChannelLevel(usize, f32),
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
    // Landing below-the-hero demos
    LandingStatesButtonClick,
    LandingStatesFocus(u8),
    LandingGlassPrev,
    LandingGlassTogglePlay,
    LandingGlassNext,
    LandingThemeToggleEnabled,
}

pub enum DemoState {
    NowPlaying(hero::NowPlayingState),
    CommandBar(hero::CommandBarState),
    AudioMixer(hero::AudioMixerState),
    LandingStates(landing::LandingStatesDemo),
    LandingGlass(landing::LandingGlassDemo),
    LandingThemeDark(landing::LandingThemeDemo),
    LandingThemeLight(landing::LandingThemeDemo),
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
            "now-playing" => Some(Self::NowPlaying(hero::NowPlayingState::default())),
            "command-bar" => Some(Self::CommandBar(hero::CommandBarState::default())),
            "audio-mixer" => Some(Self::AudioMixer(hero::AudioMixerState::default())),
            "landing-states" => Some(Self::LandingStates(landing::LandingStatesDemo::default())),
            "landing-glass" => Some(Self::LandingGlass(landing::LandingGlassDemo::default())),
            "landing-theme-dark" => Some(Self::LandingThemeDark(landing::LandingThemeDemo::new(true))),
            "landing-theme-light" => Some(Self::LandingThemeLight(landing::LandingThemeDemo::new(false))),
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
            Self::NowPlaying(_) | Self::CommandBar(_) | Self::AudioMixer(_) => HERO_BG,
            Self::LandingStates(_) => landing::LANDING_STATES_BG,
            Self::LandingGlass(_) => landing::LANDING_GLASS_BG,
            Self::LandingThemeDark(_) => landing::LANDING_THEME_DARK_BG,
            Self::LandingThemeLight(_) => landing::LANDING_THEME_LIGHT_BG,
            _ => STAGE_BG,
        }
    }

    pub fn state_mask(&self) -> u32 {
        match self {
            Self::LandingStates(s) => s.state_mask(),
            Self::LandingGlass(s) => s.flags,
            Self::LandingThemeDark(s) | Self::LandingThemeLight(s) => {
                (s.palette_idx as u32) | if s.enabled { 1 << 8 } else { 0 }
            }
            _ => 0,
        }
    }

    pub fn set_params(&mut self, a: u32, _b: u32) -> bool {
        match self {
            Self::LandingStates(s) => {
                let target = (a as u8).min(2);
                if s.focus_target != target {
                    s.set_focus_target(target);
                    true
                } else {
                    false
                }
            }
            Self::LandingGlass(s) => {
                let next = a & 0x1f;
                if s.flags != next {
                    s.set_flags(next);
                    true
                } else {
                    false
                }
            }
            Self::LandingThemeDark(s) | Self::LandingThemeLight(s) => {
                let next = (a as usize) % 4;
                if s.palette_idx != next {
                    s.set_palette(next);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    pub fn handle_tab(&mut self, shift: bool) -> bool {
        match self {
            Self::LandingStates(s) => {
                s.cycle_focus(shift);
                true
            }
            _ => false,
        }
    }

    pub fn needs_tick(&self) -> bool {
        match self {
            Self::NowPlaying(s) => s.playing,
            Self::LandingGlass(s) => s.playing,
            _ => false,
        }
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        match self {
            Self::NowPlaying(s) => s.tick(dt_ms),
            Self::LandingGlass(s) => s.tick(dt_ms),
            _ => false,
        }
    }

    pub fn update(&mut self, msg: Msg) {
        match self {
            Self::NowPlaying(s) => s.update(msg),
            Self::CommandBar(s) => s.update(msg),
            Self::AudioMixer(s) => s.update(msg),
            Self::LandingStates(s) => s.update(msg),
            Self::LandingGlass(s) => s.update(msg),
            Self::LandingThemeDark(s) | Self::LandingThemeLight(s) => s.update(msg),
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
            Self::NowPlaying(s) => s.view(),
            Self::CommandBar(s) => s.view(),
            Self::AudioMixer(s) => s.view(),
            Self::LandingStates(s) => s.view(),
            Self::LandingGlass(s) => s.view(),
            Self::LandingThemeDark(s) | Self::LandingThemeLight(s) => s.view(),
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
