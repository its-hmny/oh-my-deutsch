//! The downloaded models in the UI: where they live, and [`ModelSetup`], the card
//! that downloads them. One card sets up the chat model Conversation and Voice
//! run on; another the speech models Voice needs. The models themselves are
//! listed in [`crate::models`].

use std::path::{Path, PathBuf};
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

use crate::models::{self, CHAT, GEMMA_TERMS, InstallError, Model, Progress, RECOGNIZER, VOICES};
use crate::ui::kit;

/// Where the models live. A global so the screenshot harness can point it elsewhere.
pub struct ModelsRoot(pub PathBuf);

impl Global for ModelsRoot {}

pub fn models_root(cx: &App) -> PathBuf {
    cx.global::<ModelsRoot>().0.clone()
}

/// The chat model's file, installed or not.
pub fn chat_model_path(cx: &App) -> PathBuf {
    CHAT.file(&models_root(cx), CHAT.files[0])
}

/// Sets where the models live. Call once at startup.
pub fn init(cx: &mut App) {
    cx.set_global(ModelsRoot(models::default_root()));
}

/// A unique element id for one model's row or control.
fn element_id(name: &str, model: &str) -> ElementId {
    ElementId::Name(format!("{name}-{model}").into())
}

/// What a [`ModelSetup`] card sets up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// The chat model, for Conversation and Voice.
    Chat,
    /// The speech recognizer and the voices, for Voice.
    Voice,
}

impl Purpose {
    /// The card's rows: what each model is for, and the model.
    fn rows(self) -> Vec<(&'static str, &'static Model)> {
        match self {
            Purpose::Chat => vec![("Chat model", &CHAT)],
            Purpose::Voice => std::iter::once(("Speech recognition", &RECOGNIZER))
                .chain(VOICES.iter().map(|v| ("Voice", v)))
                .collect(),
        }
    }

    /// What still has to be downloaded before it works: the chat model, or the
    /// recognizer and the default voice.
    fn missing(self, root: &Path) -> Vec<&'static Model> {
        let models: Vec<&'static Model> = match self {
            Purpose::Chat => vec![&CHAT],
            Purpose::Voice if VOICES.iter().any(|voice| voice.is_installed(root)) => vec![&RECOGNIZER],
            Purpose::Voice => vec![&RECOGNIZER, &VOICES[0]],
        };
        models.into_iter().filter(|model| !model.is_installed(root)).collect()
    }

    fn id(self) -> &'static str {
        match self {
            Purpose::Chat => "chat",
            Purpose::Voice => "voice",
        }
    }
}

enum Download {
    Running { progress: Arc<Progress>, _task: Task<()> },
    Failed(InstallError),
}

/// The setup card: what a feature needs, what's installed, and the downloads.
pub struct ModelSetup {
    purpose: Purpose,
    root: PathBuf,
    downloads: Vec<(&'static str, Download)>,
    _ticker: Option<Task<()>>,
}

impl EventEmitter<()> for ModelSetup {}

impl ModelSetup {
    pub fn new(purpose: Purpose, cx: &mut Context<Self>) -> Self {
        Self { purpose, root: models_root(cx), downloads: Vec::new(), _ticker: None }
    }

    /// Whether everything the feature needs is installed.
    pub fn is_ready(&self) -> bool {
        self.purpose.missing(&self.root).is_empty()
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

    /// Downloads what's needed and isn't installed.
    fn start_required(&mut self, cx: &mut Context<Self>) {
        for model in self.purpose.missing(&self.root) {
            self.start(model, cx);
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
                        .child(div().flex_1().child(ProgressBar::new(element_id("model-progress", id)).value(percent)))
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
                    .tooltip("Remove from this computer")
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
            .id(element_id("model-row", id))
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

impl Render for ModelSetup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let ready = self.is_ready();
        let missing: u64 = self.purpose.missing(&self.root).iter().map(|model| model.size).sum();
        let download = models::megabytes(missing);

        let (title, intro) = match (self.purpose, ready) {
            (Purpose::Chat, true) => (
                "Chat model",
                "The Partner and the Tutor run on this computer. Nothing you write or say leaves it.".to_string(),
            ),
            (Purpose::Chat, false) => (
                "Set up the chat model",
                format!(
                    "Conversation and Voice run on a chat model on this computer. It needs a one-time download of {download}."
                ),
            ),
            (Purpose::Voice, true) => (
                "Speech models",
                "Speech recognition and the voices run on this computer. Nothing you say leaves it.".to_string(),
            ),
            (Purpose::Voice, false) => {
                ("Set up Voice", format!("Voice runs on this computer. It needs a one-time download of {download}."))
            }
        };
        let terms = (self.purpose == Purpose::Chat).then(|| {
            h_flex().gap_1().text_xs().text_color(muted).child("Gemma is provided under and subject to the").child(
                Button::new("gemma-terms")
                    .link()
                    .xsmall()
                    .label("Gemma Terms of Use")
                    .on_click(|_, _, cx| cx.open_url(GEMMA_TERMS)),
            )
        });

        GroupBox::new().title(title).child(
            v_flex()
                .gap_3()
                .child(div().text_sm().text_color(muted).child(intro))
                .children(self.purpose.rows().into_iter().map(|(kind, model)| self.render_row(kind, model, cx)))
                .children(terms)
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
                                .child(format!("Stored in {}", kit::short_path(&self.root))),
                        )
                        .children((!ready && !self.is_downloading()).then(|| {
                            Button::new(element_id("download-models", self.purpose.id()))
                                .primary()
                                .label(format!("Download {download}"))
                                .on_click(cx.listener(|this, _, _, cx| this.start_required(cx)))
                        })),
                ),
        )
    }
}

#[cfg(test)]
#[path = "models_tests.rs"]
mod tests;
