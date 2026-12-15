//! Voice section: talk with the Partner in German, out loud.
//!
//! The start screen is the Conversation start screen (`ChatPane` in spoken
//! mode) plus a [`ModelSetup`](crate::ui::models::ModelSetup) card that downloads
//! the speech models. An open voice chat is a [`VoiceView`]. The engine pieces live in [`crate::voice`];
//! see `docs/design/voice.md`.

mod session;

use gpui_kit::*;

pub use self::session::VoiceView;
use crate::models::{Model, VOICES};
use crate::store::Store;
use crate::ui::models::models_root;
use crate::voice::tts::Pace;

/// Voice preferences, saved in the `Store` under [`SETTINGS_KEY`] and set in Settings › Voice.
pub struct VoiceSettings {
    /// Id of the voice the Partner speaks with.
    pub voice: &'static str,
    pub pace: Pace,
    /// Listening practice: show the Partner's text only after it has been spoken.
    pub hide_text: bool,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self { voice: VOICES[0].id, pace: Pace::NORMAL, hide_text: false }
    }
}

impl Global for VoiceSettings {}

const SETTINGS_KEY: &str = "voice";

impl VoiceSettings {
    /// Reads `{"voice":"…","pace":"1.0×","hide_text":false}`; anything unknown keeps its default.
    fn from_json(json: &str) -> Self {
        let mut settings = Self::default();
        let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else { return settings };
        if let Some(voice) = VOICES.iter().find(|voice| Some(voice.id) == value["voice"].as_str()) {
            settings.voice = voice.id;
        }
        if let Some(pace) = Pace::ALL.iter().find(|pace| Some(pace.label) == value["pace"].as_str()) {
            settings.pace = *pace;
        }
        settings.hide_text = value["hide_text"].as_bool().unwrap_or(false);
        settings
    }

    fn to_json(&self) -> String {
        serde_json::json!({ "voice": self.voice, "pace": self.pace.label, "hide_text": self.hide_text }).to_string()
    }
}

/// Reads the saved voice preferences from the `Store`. Call after setting the store, and after a restore.
pub fn load_settings(cx: &mut App) {
    let saved = cx.global::<Store>().setting(SETTINGS_KEY).ok().flatten();
    cx.set_global(saved.map_or_else(VoiceSettings::default, |json| VoiceSettings::from_json(&json)));
}

/// Changes the voice preferences and saves them.
pub fn update_settings(cx: &mut App, change: impl FnOnce(&mut VoiceSettings)) {
    change(cx.global_mut::<VoiceSettings>());
    let json = cx.global::<VoiceSettings>().to_json();
    if let Err(err) = cx.global_mut::<Store>().set_setting(SETTINGS_KEY, &json) {
        eprintln!("couldn't save the voice settings: {err}");
    }
}

/// Registers the voice chat's key bindings. Call once at startup.
pub fn init(cx: &mut App) {
    cx.set_global(VoiceSettings::default());
    session::init(cx);
}

/// The installed voices, in manifest order.
pub fn installed_voices(cx: &App) -> Vec<&'static Model> {
    let root = models_root(cx);
    VOICES.iter().filter(|voice| voice.is_installed(&root)).collect()
}
