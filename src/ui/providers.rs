//! The chat providers' settings and status, shared by Conversation, Voice and
//! Settings › Providers. The providers themselves live in [`crate::chat::provider`].

use gpui_kit::*;

use crate::chat::provider::{self, Backend, Health, Provider, ProviderSettings};
use crate::store::Store;

/// Every provider's settings, in [`provider::all`] order. Saved in the `Store`
/// under `provider.<id>`.
pub struct ProviderConfigs(Vec<ProviderSettings>);

impl Global for ProviderConfigs {}

fn key(provider: &dyn Provider) -> String {
    format!("provider.{}", provider.id())
}

fn index(provider: &dyn Provider) -> usize {
    provider::all().iter().position(|other| other.id() == provider.id()).expect("a listed provider")
}

/// Sets every provider's default settings. Call once at startup.
pub fn init(cx: &mut App) {
    cx.set_global(ProviderConfigs(provider::all().iter().map(|&provider| ProviderSettings::new(provider)).collect()));
}

/// Reads the saved provider settings from the `Store`. Call after setting the store, and after a restore.
pub fn load_settings(cx: &mut App) {
    let store = cx.global::<Store>();
    let configs = provider::all()
        .iter()
        .map(|&provider| match store.setting(&key(provider)).ok().flatten() {
            Some(json) => ProviderSettings::from_json(provider, &json),
            None => ProviderSettings::new(provider),
        })
        .collect();
    cx.set_global(ProviderConfigs(configs));
}

pub fn settings<'a>(provider: &dyn Provider, cx: &'a App) -> &'a ProviderSettings {
    &cx.global::<ProviderConfigs>().0[index(provider)]
}

/// Changes a provider's settings and saves them.
pub fn update_settings(provider: &dyn Provider, cx: &mut App, change: impl FnOnce(&mut ProviderSettings)) {
    let settings = &mut cx.global_mut::<ProviderConfigs>().0[index(provider)];
    change(settings);
    let json = settings.to_json();
    if let Err(err) = cx.global_mut::<Store>().set_setting(&key(provider), &json) {
        eprintln!("couldn't save the {} settings: {err}", provider.name());
    }
}

/// What a new chat runs on: the first enabled provider, with its settings.
pub fn backend(cx: &App) -> Backend {
    let configs = &cx.global::<ProviderConfigs>().0;
    let (provider, settings) = provider::all()
        .iter()
        .zip(configs)
        .find(|(_, settings)| settings.enabled)
        .unwrap_or((&provider::all()[0], &configs[0]));
    Backend { provider: *provider, settings: settings.clone() }
}

/// Whether each provider's CLI works, from the last check. Emits `()` when a check finishes.
pub struct ProviderStatus {
    /// In [`provider::all`] order; `None` while checking.
    health: Vec<Option<Health>>,
    _checks: Vec<Task<()>>,
}

impl EventEmitter<()> for ProviderStatus {}

impl ProviderStatus {
    /// Starts checking every provider.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self { health: vec![None; provider::all().len()], _checks: Vec::new() };
        this.check(cx);
        this
    }

    /// Checks every provider again, off the UI thread.
    pub fn check(&mut self, cx: &mut Context<Self>) {
        self.health.iter_mut().for_each(|health| *health = None);
        self._checks = provider::all()
            .iter()
            .enumerate()
            .map(|(ix, &provider)| {
                let backend = Backend { provider, settings: settings(provider, cx).clone() };
                cx.spawn(async move |this, cx| {
                    let health = cx.background_spawn(async move { backend.health() }).await;
                    let _ = this.update(cx, |this, cx| {
                        this.health[ix] = Some(health);
                        cx.emit(());
                        cx.notify();
                    });
                })
            })
            .collect();
        cx.notify();
    }

    /// Checks again unless the provider new chats run on is known to work,
    /// e.g. when the learner comes back after installing or signing in.
    pub fn check_unless_ready(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.active(cx), (_, Some(Health::Ready { .. }))) {
            self.check(cx);
        }
    }

    /// `None` while checking.
    pub fn health(&self, provider: &dyn Provider) -> Option<&Health> {
        self.health[index(provider)].as_ref()
    }

    /// The provider new chats run on, and its health.
    pub fn active(&self, cx: &App) -> (&'static dyn Provider, Option<&Health>) {
        let provider = backend(cx).provider;
        (provider, self.health(provider))
    }

    /// Pretends every provider is ready, for `examples/screenshots.rs`. Never runs a CLI.
    #[cfg(feature = "screenshots")]
    pub fn assume_ready(&mut self, cx: &mut Context<Self>) {
        self._checks.clear();
        self.health = provider::all()
            .iter()
            .map(|_| Some(Health::Ready { binary: "/usr/local/bin/claude".into(), version: Some("2.1.4".into()) }))
            .collect();
        cx.notify();
    }
}
