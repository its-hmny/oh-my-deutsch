//! Which chat model Conversation and Voice run on: the local one (the default),
//! or a cloud model with the learner's API key. The choice is saved in the
//! `Store` under [`SETTINGS_KEY`] and set in Settings › Chat model; the keys live
//! in the system keychain ([`keys`]) and are read once, off the UI thread.

use std::collections::HashMap;

use gpui_kit::*;

use crate::chat::Backend;
use crate::chat::cloud::{CloudConfig, ModelChoice, Provider, keys};
use crate::store::Store;
use crate::ui::models::chat_model_path;

const SETTINGS_KEY: &str = "chat_model";

/// What the keychain holds for a provider.
#[derive(Clone, Debug, PartialEq)]
pub enum KeyState {
    /// Not read yet.
    Reading,
    Missing,
    Saved(String),
    /// The keychain couldn't be read or written.
    Failed(String),
}

impl KeyState {
    pub fn key(&self) -> Option<&str> {
        match self {
            KeyState::Saved(key) => Some(key),
            _ => None,
        }
    }
}

#[derive(Default)]
pub struct ChatModelSettings {
    /// `None` for the local model.
    pub provider: Option<Provider>,
    /// The model picked per provider; the provider's default when there's none.
    models: HashMap<Provider, String>,
    keys: HashMap<Provider, KeyState>,
}

impl Global for ChatModelSettings {}

impl ChatModelSettings {
    /// Reads `{"provider":"anthropic","models":{"anthropic":"claude-haiku-5-5"}}`;
    /// anything unknown keeps its default.
    fn from_json(json: &str) -> Self {
        let mut settings = Self::default();
        let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else { return settings };
        settings.provider = value["provider"].as_str().and_then(Provider::from_id);
        for provider in Provider::ALL {
            if let Some(model) = value["models"][provider.id()].as_str()
                && provider.models().iter().any(|choice| choice.id == model)
            {
                settings.models.insert(provider, model.to_string());
            }
        }
        settings
    }

    fn to_json(&self) -> String {
        let models: serde_json::Map<String, serde_json::Value> =
            self.models.iter().map(|(provider, model)| (provider.id().to_string(), model.clone().into())).collect();
        serde_json::json!({ "provider": self.provider.map_or("local", Provider::id), "models": models }).to_string()
    }

    /// The model picked for `provider`.
    pub fn model(&self, provider: Provider) -> &'static ModelChoice {
        let id = self.models.get(&provider).map_or(provider.default_model(), String::as_str);
        provider.models().iter().find(|choice| choice.id == id).unwrap_or(&provider.models()[0])
    }

    pub fn set_model(&mut self, provider: Provider, model: &str) {
        self.models.insert(provider, model.to_string());
    }

    pub fn key(&self, provider: Provider) -> &KeyState {
        self.keys.get(&provider).unwrap_or(&KeyState::Reading)
    }

    /// The cloud model chosen, with its key; `None` for the local model.
    pub fn cloud(&self) -> Option<CloudConfig> {
        let provider = self.provider?;
        let key = self.key(provider).key().unwrap_or_default().to_string();
        Some(CloudConfig { provider, model: self.model(provider).id.to_string(), key })
    }

    /// `Claude Haiku 5.5 via Anthropic`, for a cloud model.
    pub fn describe(&self) -> Option<String> {
        let provider = self.provider?;
        Some(format!("{} via {}", self.model(provider).label, provider.name()))
    }
}

/// Reads the saved choice from the `Store`, and starts reading the keys. Call after
/// setting the store, and after a restore.
pub fn load_settings(cx: &mut App) {
    let saved = cx.global::<Store>().setting(SETTINGS_KEY).ok().flatten();
    let mut settings = saved.map_or_else(ChatModelSettings::default, |json| ChatModelSettings::from_json(&json));
    // The keys aren't in the store, so a restore keeps them.
    if let Some(old) = cx.try_global::<ChatModelSettings>() {
        settings.keys = old.keys.clone();
    }
    let unread: Vec<Provider> =
        Provider::ALL.into_iter().filter(|provider| !settings.keys.contains_key(provider)).collect();
    cx.set_global(settings);
    for provider in unread {
        read_key(provider, cx);
    }
}

/// Changes the choice and saves it.
pub fn update_settings(cx: &mut App, change: impl FnOnce(&mut ChatModelSettings)) {
    change(cx.global_mut::<ChatModelSettings>());
    let json = cx.global::<ChatModelSettings>().to_json();
    if let Err(err) = cx.global_mut::<Store>().set_setting(SETTINGS_KEY, &json) {
        eprintln!("couldn't save the chat model settings: {err}");
    }
}

fn set_key_state(provider: Provider, state: KeyState, cx: &mut App) {
    cx.global_mut::<ChatModelSettings>().keys.insert(provider, state);
}

/// Reads `provider`'s key from the keychain in the background.
fn read_key(provider: Provider, cx: &mut App) {
    let read = cx.background_spawn(async move { keys::read(provider) });
    cx.spawn(async move |cx| {
        let state = match read.await {
            Ok(Some(key)) => KeyState::Saved(key),
            Ok(None) => KeyState::Missing,
            Err(err) => KeyState::Failed(err),
        };
        cx.update(|cx| set_key_state(provider, state, cx));
    })
    .detach();
}

/// Saves `key` for `provider` in the keychain, in the background; `on_done` gets
/// the keychain's error, if any.
pub fn save_key(
    provider: Provider,
    key: String,
    on_done: impl FnOnce(Option<String>, &mut App) + 'static,
    cx: &mut App,
) {
    let key = key.trim().to_string();
    let saved = key.clone();
    let write = cx.background_spawn(async move { keys::save(provider, &saved) });
    cx.spawn(async move |cx| {
        let result = write.await;
        cx.update(|cx| {
            let error = result.err();
            if error.is_none() {
                set_key_state(provider, KeyState::Saved(key), cx);
            }
            on_done(error, cx);
        });
    })
    .detach();
}

/// Removes `provider`'s key from the keychain, in the background.
pub fn remove_key(provider: Provider, on_done: impl FnOnce(Option<String>, &mut App) + 'static, cx: &mut App) {
    let write = cx.background_spawn(async move { keys::remove(provider) });
    cx.spawn(async move |cx| {
        let result = write.await;
        cx.update(|cx| {
            let error = result.err();
            if error.is_none() {
                set_key_state(provider, KeyState::Missing, cx);
            }
            on_done(error, cx);
        });
    })
    .detach();
}

/// What a new or reopened chat runs on.
pub fn backend(cx: &App) -> Backend {
    match cx.global::<ChatModelSettings>().cloud() {
        Some(cloud) => Backend::Cloud(cloud),
        None => Backend::Local(chat_model_path(cx)),
    }
}

/// Sets the default choice before the store is read. Call once at startup.
pub fn init(cx: &mut App) {
    cx.set_global(ChatModelSettings::default());
}

#[cfg(test)]
#[path = "chat_model_tests.rs"]
mod tests;
