//! The player's settings: sound, graphics, camera and interface size, kept between matches. On
//! the desktop in a file in the system's settings folder, in the browser in the page's local
//! storage. Presentation only: nothing here reaches the simulation, so no setting can change
//! how a match plays out or replays.

use serde::{Deserialize, Serialize};

use crate::render::pipeline::Quality;

/// The interface's size, as a share of the system's own: smallest, largest, and a step.
pub const UI_SCALE_RANGE: (f32, f32) = (0.75, 1.5);
pub const UI_SCALE_STEP: f32 = 0.05;
/// How fast the arrow keys and the screen's edges move the camera, as a share of the usual.
pub const PAN_SPEED_RANGE: (f32, f32) = (0.5, 2.0);
/// A volume steps by this much on the keys (- and =).
pub const VOLUME_KEY_STEP: u8 = 10;
/// How near the edge of the window, in points, the pointer must be to move the camera.
pub const EDGE_SCROLL_POINTS: f64 = 6.0;

/// Where settings live in the browser's local storage, beside the page's other keys.
#[cfg(target_arch = "wasm32")]
const STORAGE_KEY: &str = "sim-engine-settings";
/// The folder for them on the desktop, under the system's settings folder. Kept apart from the
/// game's shown name, so that a rename keeps everyone's settings.
#[cfg(not(target_arch = "wasm32"))]
const FOLDER: &str = "sim-engine";

/// The graphics quality the player picked, or the platform's own (`Quality::default_for_platform`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QualityChoice {
    #[default]
    Automatic,
    Low,
    High,
}

impl QualityChoice {
    pub const ALL: [Self; 3] = [Self::Automatic, Self::Low, Self::High];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Low => "Low",
            Self::High => "High",
        }
    }

    pub const fn quality(self) -> Quality {
        match self {
            Self::Automatic => Quality::default_for_platform(),
            Self::Low => Quality::Low,
            Self::High => Quality::High,
        }
    }
}

/// Everything the player can set. A field missing from a saved file takes its default, and
/// one out of range is brought back into it (`clamped`), so that an old or edited file always
/// loads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Everything together, in percent.
    pub volume: u8,
    pub muted: bool,
    /// The continuous sounds: building, factories, the sea, engines and aircraft, in percent.
    pub ambience: u8,
    /// The sounds that play once: guns, hits and explosions, in percent.
    pub effects: u8,
    pub quality: QualityChoice,
    pub bloom: bool,
    /// The interface's size, as a share of the system's own.
    pub ui_scale: f32,
    /// How fast the camera pans, as a share of the usual.
    pub pan_speed: f32,
    /// Whether holding the pointer at the window's edge pans the camera.
    pub edge_scroll: bool,
    /// Whether the heaviest guns shake the view as they fire nearby, zoomed in.
    pub screen_shake: bool,
    /// Whether matches add what they built and destroyed to the world tally (`world_tally`).
    pub world_tally: bool,
    /// Letter keys moved to other keys: each of the game's letters to the key the player
    /// presses for it, only those not on their own (`hotkeys::Keymap`).
    pub keys: std::collections::BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { volume: 60, muted: false, ambience: 100, effects: 100, quality: QualityChoice::Automatic, bloom: false, ui_scale: 1.0, pan_speed: 1.0, edge_scroll: false, screen_shake: true, world_tally: true, keys: std::collections::BTreeMap::new() }
    }
}

impl Settings {
    /// These settings with every value inside its range.
    pub fn clamped(mut self) -> Self {
        self.volume = self.volume.min(100);
        self.ambience = self.ambience.min(100);
        self.effects = self.effects.min(100);
        self.ui_scale = finite_or(self.ui_scale, 1.0).clamp(UI_SCALE_RANGE.0, UI_SCALE_RANGE.1);
        self.pan_speed = finite_or(self.pan_speed, 1.0).clamp(PAN_SPEED_RANGE.0, PAN_SPEED_RANGE.1);
        self
    }

    /// Reads settings from their saved text. Text that cannot be read at all gives the defaults.
    pub fn from_text(text: &str) -> Self {
        toml::from_str::<Self>(text).unwrap_or_default().clamped()
    }

    pub fn to_text(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }

    /// The level everything plays at, from 0 to 1.
    pub fn master_gain(&self) -> f32 {
        if self.muted { 0.0 } else { f32::from(self.volume) / 100.0 }
    }

    pub fn ambience_gain(&self) -> f32 {
        f32::from(self.ambience) / 100.0
    }

    /// Which key does which letter's work.
    pub fn keymap(&self) -> crate::input::hotkeys::Keymap {
        crate::input::hotkeys::Keymap::from_bindings(&self.keys)
    }

    /// Puts one of the game's letters on a key, swapping with what that key did.
    pub fn bind_key(&mut self, game: char, player: char) {
        let mut keymap = self.keymap();
        keymap.bind(game, player);
        self.keys = keymap.bindings();
    }

    pub fn effects_gain(&self) -> f32 {
        f32::from(self.effects) / 100.0
    }

    /// One step louder, on the = key: unmutes.
    pub fn louder(&mut self) {
        self.volume = self.volume.saturating_add(VOLUME_KEY_STEP).min(100);
        self.muted = false;
    }

    /// One step quieter, on the - key: unmutes.
    pub fn quieter(&mut self) {
        self.volume = self.volume.saturating_sub(VOLUME_KEY_STEP);
        self.muted = false;
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
    }

    /// What the resource bar shows of the sound.
    pub fn sound_label(&self) -> String {
        if self.muted {
            "[N] Muted".to_string()
        } else {
            format!("[N] Sound {}%   [-] [=]", self.volume)
        }
    }
}

fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

/// The saved settings, or the defaults where none have been saved or they cannot be read.
pub fn load() -> Settings {
    read_saved().map_or_else(Settings::default, |text| Settings::from_text(&text))
}

/// Keeps the settings for next time. A failure is logged and otherwise ignored: the game plays
/// on with what is set now.
pub fn save(settings: &Settings) {
    if let Err(error) = write_saved(&settings.to_text()) {
        log::warn!("settings not saved: {error}");
    }
}

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

#[cfg(target_arch = "wasm32")]
fn read_saved() -> Option<String> {
    storage()?.get_item(STORAGE_KEY).ok().flatten()
}

#[cfg(target_arch = "wasm32")]
fn write_saved(text: &str) -> Result<(), String> {
    storage().ok_or("no local storage")?.set_item(STORAGE_KEY, text).map_err(|error| format!("{error:?}"))
}

/// The settings file: in the system's settings folder (on Linux `$XDG_CONFIG_HOME` or
/// `~/.config`, on macOS `~/Library/Application Support`, on Windows `%APPDATA%`).
/// `SIM_ENGINE_SETTINGS` names another file, as tests do.
#[cfg(not(target_arch = "wasm32"))]
pub fn settings_path() -> Option<std::path::PathBuf> {
    use std::env::var_os;
    use std::path::PathBuf;
    if let Some(path) = var_os("SIM_ENGINE_SETTINGS") {
        return Some(PathBuf::from(path));
    }
    let base = if cfg!(target_os = "windows") {
        var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        var_os("HOME").map(|home| PathBuf::from(home).join("Library").join("Application Support"))
    } else {
        var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|path| path.is_absolute()).or_else(|| var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    }?;
    Some(base.join(FOLDER).join("settings.toml"))
}

#[cfg(not(target_arch = "wasm32"))]
fn read_saved() -> Option<String> {
    std::fs::read_to_string(settings_path()?).ok()
}

#[cfg(not(target_arch = "wasm32"))]
fn write_saved(text: &str) -> Result<(), String> {
    let path = settings_path().ok_or("no settings folder")?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| format!("cannot make {}: {error}", folder.display()))?;
    }
    std::fs::write(&path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// Which way the pointer at the window's edge pans the camera, right and up positive, each
/// -1, 0 or 1; nothing while the pointer is outside the window.
pub fn edge_pan(cursor: [f64; 2], viewport: [f64; 2], pixels_per_point: f64, inside: bool) -> [f64; 2] {
    if !inside {
        return [0.0, 0.0];
    }
    let edge = EDGE_SCROLL_POINTS * pixels_per_point;
    let axis = |at: f64, size: f64| {
        if at <= edge {
            -1.0
        } else if at >= size - edge {
            1.0
        } else {
            0.0
        }
    };
    // Screen y grows downward; up on the screen is up for the camera.
    [axis(cursor[0], viewport[0]), -axis(cursor[1], viewport[1])]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_saving_and_reading_back() {
        let settings = Settings { volume: 35, muted: true, ambience: 20, effects: 80, quality: QualityChoice::Low, bloom: true, ui_scale: 1.25, pan_speed: 1.5, edge_scroll: true, screen_shake: false, world_tally: false, keys: [("M".to_string(), "H".to_string()), ("H".to_string(), "M".to_string())].into_iter().collect() };
        assert_eq!(Settings::from_text(&settings.to_text()), settings);
    }

    #[test]
    fn binding_keys_keeps_only_what_moved() {
        let mut settings = Settings::default();
        settings.bind_key('M', 'H');
        assert_eq!(settings.keys.len(), 2);
        assert_eq!(settings.keymap().physical_of('M'), 'H');
        settings.bind_key('M', 'M');
        assert!(settings.keys.is_empty());
    }

    #[test]
    fn missing_fields_take_their_defaults() {
        let settings = Settings::from_text("volume = 40\n");
        assert_eq!(settings, Settings { volume: 40, ..Settings::default() });
    }

    #[test]
    fn text_that_cannot_be_read_gives_the_defaults() {
        assert_eq!(Settings::from_text("this is not = = toml"), Settings::default());
        assert_eq!(Settings::from_text("quality = \"ultra\""), Settings::default());
    }

    #[test]
    fn values_out_of_range_are_brought_back() {
        let settings = Settings::from_text("volume = 250\nui_scale = 9.0\npan_speed = 0.0\nambience = 101\n");
        assert_eq!(settings.volume, 100);
        assert_eq!(settings.ambience, 100);
        assert!((settings.ui_scale - UI_SCALE_RANGE.1).abs() < f32::EPSILON);
        assert!((settings.pan_speed - PAN_SPEED_RANGE.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_volume_keys_step_and_unmute() {
        let mut settings = Settings { volume: 95, muted: true, ..Settings::default() };
        settings.louder();
        assert_eq!((settings.volume, settings.muted), (100, false));
        settings.toggle_mute();
        assert!(settings.master_gain() == 0.0);
        settings.quieter();
        assert_eq!((settings.volume, settings.muted), (90, false));
        settings.volume = 5;
        settings.quieter();
        assert_eq!(settings.volume, 0);
        settings.toggle_mute();
        assert_eq!(settings.sound_label(), "[N] Muted");
        settings.toggle_mute();
        assert_eq!(settings.sound_label(), "[N] Sound 0%   [-] [=]");
    }

    #[test]
    fn the_pointer_at_an_edge_pans_that_way() {
        let viewport = [1000.0, 800.0];
        assert_eq!(edge_pan([500.0, 400.0], viewport, 1.0, true), [0.0, 0.0]);
        assert_eq!(edge_pan([0.0, 400.0], viewport, 1.0, true), [-1.0, 0.0]);
        assert_eq!(edge_pan([999.0, 0.0], viewport, 1.0, true), [1.0, 1.0]);
        assert_eq!(edge_pan([500.0, 799.0], viewport, 1.0, true), [0.0, -1.0]);
        // The edge is wider on a screen with more pixels to a point.
        assert_eq!(edge_pan([10.0, 400.0], viewport, 2.0, true), [-1.0, 0.0]);
        assert_eq!(edge_pan([0.0, 0.0], viewport, 1.0, false), [0.0, 0.0]);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_settings_file_is_in_its_own_folder() {
        if std::env::var_os("SIM_ENGINE_SETTINGS").is_none() {
            if let Some(path) = settings_path() {
                assert!(path.ends_with("sim-engine/settings.toml"), "{}", path.display());
            }
        }
    }
}
