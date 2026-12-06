//! Voice section: talk with the Partner in German, out loud.
//!
//! The start screen is the Conversation start screen (`ChatPane` in spoken
//! mode) plus [`VoiceSetup`], the card that downloads the speech models. An open
//! voice chat is a [`VoiceView`]. The engine pieces live in [`crate::voice`];
//! see `docs/design/voice.md`.

mod session;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    group_box::GroupBox,
    h_flex,
    progress::Progress as ProgressBar,
    v_flex,
};
use gpui_kit::*;

pub use self::session::VoiceView;
use crate::store::Store;
use crate::voice::models::{self, InstallError, Model, Progress, RECOGNIZER, VOICES};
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

/// Where the models live. A global so the screenshot harness can point it elsewhere.
pub struct ModelsRoot(pub PathBuf);

impl Global for ModelsRoot {}

pub fn models_root(cx: &App) -> PathBuf {
    cx.global::<ModelsRoot>().0.clone()
}

/// Registers the voice chat's key bindings. Call once at startup.
pub fn init(cx: &mut App) {
    cx.set_global(VoiceSettings::default());
    cx.set_global(ModelsRoot(models::default_root()));
    session::init(cx);
}

/// A unique element id for one model's row or control.
fn element_id(name: &str, model: &str) -> ElementId {
    ElementId::Name(format!("{name}-{model}").into())
}

/// `path` with the home folder shown as `~`.
pub fn tilde(path: &std::path::Path) -> String {
    match dirs::home_dir().and_then(|home| path.strip_prefix(home).ok().map(|rest| rest.to_owned())) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// The installed voices, in manifest order.
pub fn installed_voices(cx: &App) -> Vec<&'static Model> {
    let root = models_root(cx);
    VOICES.iter().filter(|voice| voice.is_installed(&root)).collect()
}

enum Download {
    Running { progress: Arc<Progress>, _task: Task<()> },
    Failed(InstallError),
}

/// The setup card: what Voice needs, what's installed, and the downloads.
pub struct VoiceSetup {
    root: PathBuf,
    downloads: Vec<(&'static str, Download)>,
    _ticker: Option<Task<()>>,
}

impl EventEmitter<()> for VoiceSetup {}

impl VoiceSetup {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { root: models_root(cx), downloads: Vec::new(), _ticker: None }
    }

    /// Whether the recognizer and at least one voice are installed.
    pub fn is_ready(&self) -> bool {
        RECOGNIZER.is_installed(&self.root) && VOICES.iter().any(|voice| voice.is_installed(&self.root))
    }

    fn download(&self, id: &str) -> Option<&Download> {
        self.downloads.iter().find(|(model, _)| *model == id).map(|(_, download)| download)
    }

    fn is_downloading(&self) -> bool {
        self.downloads.iter().any(|(_, download)| matches!(download, Download::Running { .. }))
    }

    fn start(&mut self, model: &'static Model, cx: &mut Context<Self>) {
        if matches!(self.download(model.id), Some(Download::Running { .. })) || model.is_installed(&self.root) {
            return;
        }
        let progress = Progress::new();
        let root = self.root.clone();
        let task = {
            let progress = progress.clone();
            cx.spawn(async move |this, cx| {
                let result = cx.background_spawn(async move { models::install(model, &root, &progress) }).await;
                let _ = this.update(cx, |this, cx| {
                    this.downloads.retain(|(id, _)| *id != model.id);
                    match result {
                        Ok(()) | Err(InstallError::Cancelled) => {}
                        Err(error) => this.downloads.push((model.id, Download::Failed(error))),
                    }
                    cx.emit(());
                    cx.notify();
                });
            })
        };
        self.downloads.retain(|(id, _)| *id != model.id);
        self.downloads.push((model.id, Download::Running { progress, _task: task }));
        self.tick(cx);
        cx.notify();
    }

    /// Downloads what Voice needs and isn't installed: the recognizer and the default voice.
    fn start_required(&mut self, cx: &mut Context<Self>) {
        self.start(&RECOGNIZER, cx);
        if !VOICES.iter().any(|voice| voice.is_installed(&self.root)) {
            self.start(&VOICES[0], cx);
        }
    }

    fn cancel(&mut self, id: &str) {
        if let Some(Download::Running { progress, .. }) = self.download(id) {
            progress.cancel();
        }
    }

    /// Redraws while downloads run, so the progress bars move.
    fn tick(&mut self, cx: &mut Context<Self>) {
        if self._ticker.is_some() {
            return;
        }
        self._ticker = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(200)).await;
                let running = this.update(cx, |this, cx| {
                    cx.notify();
                    let running = this.is_downloading();
                    if !running {
                        this._ticker = None;
                    }
                    running
                });
                if !matches!(running, Ok(true)) {
                    break;
                }
            }
        }));
    }

    fn confirm_remove(&self, model: &'static Model, window: &mut Window, cx: &mut Context<Self>) {
        let setup = cx.entity().downgrade();
        let size = models::megabytes(model.installed_size(&self.root));
        window.open_alert_dialog(cx, move |alert, _, _| {
            let setup = setup.clone();
            alert
                .title(format!("Remove “{}”?", model.title))
                .description(format!("This frees {size}. You can download it again later."))
                .confirm()
                .ok_text("Remove")
                .ok_variant(ButtonVariant::Danger)
                .cancel_text("Cancel")
                .on_ok(move |_, _, cx| {
                    let _ = setup.update(cx, |this, cx| {
                        if let Err(err) = models::remove(model, &this.root) {
                            this.downloads.push((model.id, Download::Failed(InstallError::Disk(err))));
                        }
                        cx.emit(());
                        cx.notify();
                    });
                    true
                })
        });
    }

    fn render_row(&self, kind: &'static str, model: &'static Model, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let installed = model.is_installed(&self.root);
        let id = model.id;
        let (status, action): (AnyElement, AnyElement) = match self.download(id) {
            Some(Download::Running { progress, .. }) => {
                let done = progress.done.load(Ordering::Relaxed);
                let percent = (done as f32 / model.size as f32 * 100.0).min(100.0);
                (
                    h_flex()
                        .gap_2()
                        .w(px(220.))
                        .child(div().flex_1().child(ProgressBar::new(element_id("voice-progress", id)).value(percent)))
                        .child(div().text_sm().text_color(muted).child(format!("{percent:.0} %")))
                        .into_any_element(),
                    Button::new(element_id("cancel-model", id))
                        .ghost()
                        .small()
                        .label("Cancel")
                        .on_click(cx.listener(move |this, _, _, _| this.cancel(id)))
                        .into_any_element(),
                )
            }
            Some(Download::Failed(error)) => (
                div().text_sm().text_color(cx.theme().danger).child(error.to_string()).into_any_element(),
                Button::new(element_id("retry-model", id))
                    .small()
                    .icon(IconName::RotateCw)
                    .label("Retry")
                    .on_click(cx.listener(move |this, _, _, cx| this.start(model, cx)))
                    .into_any_element(),
            ),
            None if installed => (
                div().text_sm().text_color(muted).child("Installed").into_any_element(),
                Button::new(element_id("remove-model", id))
                    .ghost()
                    .small()
                    .icon(IconName::Delete)
                    .tooltip("Remove from this Mac")
                    .on_click(cx.listener(move |this, _, window, cx| this.confirm_remove(model, window, cx)))
                    .into_any_element(),
            ),
            None => (
                div().text_sm().text_color(muted).child("Not installed").into_any_element(),
                Button::new(element_id("download-model", id))
                    .small()
                    .label("Download")
                    .on_click(cx.listener(move |this, _, _, cx| this.start(model, cx)))
                    .into_any_element(),
            ),
        };
        h_flex()
            .id(element_id("voice-model", id))
            .gap_3()
            .child(
                v_flex().flex_1().min_w_0().child(div().font_weight(FontWeight::MEDIUM).child(model.title)).child(
                    div().text_sm().text_color(muted).child(format!("{kind} · {}", models::megabytes(model.size))),
                ),
            )
            .child(status)
            .child(action)
            .into_any_element()
    }
}

impl Render for VoiceSetup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let ready = self.is_ready();
        let missing: u64 = std::iter::once(&RECOGNIZER)
            .chain((!VOICES.iter().any(|voice| voice.is_installed(&self.root))).then_some(&VOICES[0]))
            .filter(|model| !model.is_installed(&self.root))
            .map(|model| model.size)
            .sum();

        let intro = if ready {
            "Speech recognition and the voices run on this Mac. Nothing you say leaves it, apart from the text sent to Claude.".to_string()
        } else {
            format!("Voice runs on this Mac. It needs a one-time download of {}.", models::megabytes(missing))
        };

        GroupBox::new().title(if ready { "Speech models" } else { "Set up Voice" }).child(
            v_flex()
                .gap_3()
                .child(div().text_sm().text_color(muted).child(intro))
                .child(self.render_row("Speech recognition", &RECOGNIZER, cx))
                .children(VOICES.iter().map(|voice| self.render_row("Voice", voice, cx)))
                .child(
                    h_flex()
                        .gap_3()
                        .justify_between()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(muted)
                                .child(format!("Stored in {}", tilde(&self.root))),
                        )
                        .children((!ready && !self.is_downloading()).then(|| {
                            Button::new("download-voice-models")
                                .primary()
                                .label(format!("Download {}", models::megabytes(missing)))
                                .on_click(cx.listener(|this, _, _, cx| this.start_required(cx)))
                        })),
                ),
        )
    }
}
