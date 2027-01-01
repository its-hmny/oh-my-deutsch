//! Settings section (⌘,): the Data page (what's stored, backing up and
//! restoring), the Voice page (voice, pace, hidden text, speech models) and the
//! Chat model page (the model Conversation and Voice run on: the local one, or a
//! cloud model with its API key). See `docs/design/backup.md` and
//! `docs/design/chat.md`.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    alert::Alert,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    scroll::ScrollableElement as _,
    switch::Switch,
    tab::{Tab as TabItem, TabBar},
    v_flex,
};
use gpui_kit::*;

use crate::chat::ChatError;
use crate::chat::cloud::{self, Provider};
use crate::chat::llama::{self, Gpu, Placement};
use crate::models::VOICES;
use crate::stats;
use crate::store::Store;
use crate::store::backup::{self, BackupInfo};
use crate::ui::backup::{self as backup_ui, OnRestored, REVEAL};
use crate::ui::chat_model::{self, ChatModelSettings, KeyState};
use crate::ui::kit;
use crate::ui::models::ModelSetup;
use crate::ui::voice::{self, VoiceSettings, installed_voices};
use crate::voice::tts::Pace;

/// Asks the root view to rebuild the panes, after a restore from this pane.
pub struct Restored;

/// Width of the header and the page below it, centred in the pane.
const COLUMN_WIDTH: Pixels = px(760.);
const PAGES: [&str; 3] = ["Data", "Voice", "Chat model"];
const VOICE: usize = 1;
const CHAT_MODEL: usize = 2;

pub struct SettingsPane {
    voice_setup: Entity<ModelSetup>,
    chat_setup: Entity<ModelSetup>,
    /// The open tab, an index into [`PAGES`].
    page: usize,
    /// What the Data page shows, for the store revision it was read at.
    data: Option<(u64, Rc<Data>)>,
    /// Where a cloud provider's API key is pasted; made with the first render that needs it.
    key_input: Option<Entity<InputState>>,
    /// What was last done with the chosen provider's key, shown under it.
    key_status: Option<(Provider, KeyStatus)>,
    /// The GPU the chat model can run on, once llama.cpp has looked.
    gpu: Option<Option<Gpu>>,
    _subscriptions: [Subscription; 3],
    _key_input_subscription: Option<Subscription>,
}

/// Saving, removing or checking an API key, and how it went.
#[derive(Clone, Debug, PartialEq)]
enum KeyStatus {
    Busy(&'static str),
    Works,
    Failed(String),
}

impl EventEmitter<Restored> for SettingsPane {}

/// What the Data page shows.
struct Data {
    /// `1,956 answers, 13 lesson runs and 8 chats`, or why it couldn't be read.
    contents: String,
    /// `December 3, 2026, 09:12, to Oh My Deutsch 2026-12-03.db`.
    last_backup: Option<String>,
    copies: Vec<SafetyCopy>,
}

struct SafetyCopy {
    path: PathBuf,
    /// When the restore that made it happened.
    made: String,
    info: BackupInfo,
}

/// `December 3, 2026, 09:12`.
fn when(store: &Store, at: i64) -> String {
    store.local_time(at).map(|(day, time)| format!("{}, {time}", stats::date_label(day))).unwrap_or_default()
}

impl Data {
    fn read(store: &Store, backups_dir: &std::path::Path) -> Self {
        let contents = match store.summary() {
            Ok(info) => backup_ui::counts(&info),
            Err(err) => format!("couldn’t read your progress ({err})"),
        };
        let last_backup = store.last_backup().ok().flatten().map(|last| {
            let name = last.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            format!("{}, to {name}", when(store, last.at))
        });
        // A copy that no longer opens as a backup is left out rather than offered.
        let copies = backup::safety_copies(backups_dir)
            .into_iter()
            .filter_map(|copy| {
                let info = backup::inspect(&copy.path).ok()?;
                let (year, month, day, time) = copy.made;
                Some(SafetyCopy {
                    path: copy.path,
                    made: format!("{}, {time}", stats::civil_label(year, month, day)),
                    info,
                })
            })
            .collect();
        Self { contents, last_backup, copies }
    }
}

impl SettingsPane {
    /// `voice_setup` is the speech models' download state, shared with the Voice pane;
    /// `chat_setup` the chat model's, shared with Conversation and Voice.
    pub fn new(voice_setup: Entity<ModelSetup>, chat_setup: Entity<ModelSetup>, cx: &mut Context<Self>) -> Self {
        let subscriptions = [
            cx.subscribe(&voice_setup, |_, _, _, cx| cx.notify()),
            cx.subscribe(&chat_setup, |_, _, _, cx| cx.notify()),
            cx.observe_global::<ChatModelSettings>(|_, cx| cx.notify()),
        ];
        // Looking sets up llama.cpp and asks the GPU driver, which can take a moment.
        cx.spawn(async move |this, cx| {
            let gpu = cx.background_spawn(async { llama::gpu() }).await;
            let _ = this.update(cx, |this, cx| {
                this.gpu = Some(gpu);
                cx.notify();
            });
        })
        .detach();
        Self {
            voice_setup,
            chat_setup,
            page: 0,
            data: None,
            gpu: None,
            key_input: None,
            key_status: None,
            _subscriptions: subscriptions,
            _key_input_subscription: None,
        }
    }

    /// Opens the Voice tab, for `helpers/screenshots`.
    #[cfg(feature = "screenshots")]
    pub fn show_voice(&mut self, cx: &mut Context<Self>) {
        self.page = VOICE;
        cx.notify();
    }

    /// Opens the Chat model tab: for `helpers/screenshots`, and from a chat that needs a key.
    pub fn show_chat_model(&mut self, cx: &mut Context<Self>) {
        self.page = CHAT_MODEL;
        cx.notify();
    }

    fn data(&mut self, cx: &App) -> Rc<Data> {
        let store = cx.global::<Store>();
        if self.data.as_ref().is_none_or(|(revision, _)| *revision != store.revision()) {
            self.data = Some((store.revision(), Rc::new(Data::read(store, &backup_ui::backups_dir(cx)))));
        }
        self.data.as_ref().expect("filled above").1.clone()
    }

    fn render_data(&mut self, cx: &mut Context<Self>) -> Div {
        let data = self.data(cx);
        let pane = cx.entity().downgrade();
        let on_restored: OnRestored = Rc::new(move |_, cx| {
            let _ = pane.update(cx, |_, cx| cx.emit(Restored));
        });

        let location = crate::store::data_dir();
        let progress = row(
            "Your progress",
            format!("{}, kept in {}.", data.contents, kit::short_path(&location)),
            button("show-progress-file", REVEAL)
                .on_click(move |_, _, cx| cx.reveal_path(&location.join("progress.db"))),
            cx,
        );

        let backed_up = match &data.last_backup {
            Some(last) => format!("Last backup: {last}."),
            None => "No backups yet. Keep a copy somewhere.".to_string(),
        };
        let back_up = row(
            "Back up",
            backed_up,
            button("back-up-now", "Back Up Now…").on_click(|_, window, cx| backup_ui::back_up(window, cx)),
            cx,
        );

        let restore = row(
            "Restore",
            "Replace your progress with a backup. Your current progress is saved first.",
            button("restore-from-backup", "Restore from Backup…").on_click({
                let on_restored = on_restored.clone();
                move |_, window, cx| backup_ui::restore(on_restored.clone(), window, cx)
            }),
            cx,
        );

        let copies = data.copies.iter().enumerate().map(|(ix, copy)| {
            let (data, on_restored) = (data.clone(), on_restored.clone());
            let id = copy.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let restore =
                Button::new(SharedString::from(id)).ghost().small().label("Restore…").on_click(move |_, window, cx| {
                    let copy = &data.copies[ix];
                    let safety_dir = backup_ui::backups_dir(cx);
                    backup_ui::confirm_restore(
                        copy.path.clone(),
                        safety_dir,
                        &copy.info,
                        on_restored.clone(),
                        window,
                        cx,
                    );
                });
            row(
                format!("Before the restore on {}", copy.made),
                format!("{}.", capitalized(&backup_ui::counts(&copy.info))),
                restore,
                cx,
            )
        });

        v_flex()
            .gap_6()
            .child(intro(
                "Your progress lives in one file on this computer. Back it up to keep it safe or move it.",
                cx,
            ))
            .child(progress)
            .child(back_up)
            .child(restore)
            .children(copies)
    }

    fn render_voice(&self, cx: &mut Context<Self>) -> Div {
        let settings = cx.global::<VoiceSettings>();
        let (chosen, pace, hide_text) = (settings.voice, settings.pace, settings.hide_text);
        let installed = installed_voices(cx);
        // The voice that plays: the chosen one, or the first installed if it's gone.
        let playing = installed.iter().find(|voice| voice.id == chosen).or(installed.first()).map(|voice| voice.id);
        // With nothing installed the menu is disabled, but still names the voice that will play.
        let listed = if installed.is_empty() { VOICES.iter().collect() } else { installed.clone() };
        let voice_options = listed.iter().map(|voice| (voice.id, voice.title)).collect();
        let voice = row(
            "Voice",
            if installed.is_empty() {
                "Download a voice below first."
            } else {
                "Who the Partner speaks with. A chat that's open keeps its voice; switch it there."
            },
            dropdown(
                "voice-choice".into(),
                voice_options,
                playing.unwrap_or(VOICES[0].id),
                installed.is_empty(),
                |id, cx| {
                    if let Some(voice) = VOICES.iter().find(|voice| voice.id == id) {
                        voice::update_settings(cx, |settings| settings.voice = voice.id);
                    }
                },
            ),
            cx,
        );

        // 0.7× is left to a chat's "Slower", which plays one turn two steps down.
        let paces = Pace::ALL[1..].iter().map(|pace| (pace.label, pace.label)).collect();
        let pace = row(
            "Pace",
            "How fast the Partner speaks.",
            dropdown("voice-pace".into(), paces, pace.label, false, |label, cx| {
                if let Some(pace) = Pace::ALL.iter().find(|pace| pace.label == label) {
                    voice::update_settings(cx, |settings| settings.pace = *pace);
                }
            }),
            cx,
        );

        let hide_text = row(
            "Hide text",
            "Listening practice: show the Partner's words only after they're spoken.",
            Switch::new("voice-hide-text")
                .checked(hide_text)
                .on_click(|hide: &bool, _, cx| voice::update_settings(cx, |settings| settings.hide_text = *hide)),
            cx,
        );

        v_flex()
            .gap_6()
            .child(intro("How the Partner sounds in a voice chat, and the speech models on this computer.", cx))
            .child(voice)
            .child(pace)
            .child(hide_text)
            .child(self.voice_setup.clone())
    }
}

impl SettingsPane {
    fn render_chat_model(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let settings = cx.global::<ChatModelSettings>();
        let chosen = settings.provider;
        let mut options = vec![("local", "On this computer")];
        options.extend(Provider::ALL.map(|provider| (provider.id(), provider_label(provider))));
        let provider = row(
            "Provider",
            "On this computer is free, and nothing you write leaves it. A cloud model writes sharper \
             feedback, with your own API key, for a small charge per message.",
            dropdown("chat-provider".into(), options, chosen.map_or("local", Provider::id), false, |id, cx| {
                chat_model::update_settings(cx, |settings| settings.provider = Provider::from_id(id));
            }),
            cx,
        );

        let page = v_flex()
            .gap_6()
            .child(intro("The model the Partner and the Tutor run on, in Conversation and Voice.", cx))
            .child(provider);
        let Some(chosen) = chosen else { return page.child(self.render_use_gpu(cx)).child(self.chat_setup.clone()) };
        page.children(self.render_cloud(chosen, window, cx))
    }

    /// The local model's GPU switch, with where it runs.
    fn render_use_gpu(&self, cx: &App) -> Div {
        let (on, found) = (llama::use_gpu(), matches!(self.gpu, Some(Some(_))));
        row(
            "Use the GPU",
            gpu_description(self.gpu.as_ref(), on, llama::placement()),
            Switch::new("chat-gpu").checked(on && found).disabled(!found).on_click(|on: &bool, window, cx| {
                llama::set_use_gpu(*on);
                window.refresh();
                if let Err(err) = cx.global_mut::<Store>().set_setting(GPU_KEY, if *on { "on" } else { "off" }) {
                    eprintln!("couldn't save the GPU setting: {err}");
                }
            }),
            cx,
        )
    }

    /// The chosen cloud provider: what leaves the computer, the model, the key, the bill.
    fn render_cloud(&mut self, provider: Provider, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let settings = cx.global::<ChatModelSettings>();
        let name = provider.name();

        let privacy = Alert::warning(
            "chat-privacy",
            format!(
                "What you write or say in Conversation and Voice is sent to {name}, and handled under its \
                 privacy policy. Speech is turned into text on this computer first, and your progress and \
                 saved chats stay here."
            ),
        )
        .title(format!("Your messages go to {name}"));
        let privacy_link = external("chat-privacy-policy", "Privacy policy", provider.privacy_url());

        let model = settings.model(provider);
        let models = provider.models().iter().map(|choice| (choice.id, choice.label)).collect();
        let model_row = row(
            "Model",
            format!("{}.", model.note),
            dropdown("chat-cloud-model".into(), models, model.id, false, move |id, cx| {
                chat_model::update_settings(cx, |settings| settings.set_model(provider, id));
            }),
            cx,
        );

        let key = self.render_key(provider, window, cx);
        let usage = row(
            "Usage",
            format!("Each chat shows the tokens it used. What your key has used, and the bill, are on {name}'s site."),
            external("chat-usage", "Usage", provider.usage_url()),
            cx,
        );

        vec![
            v_flex().gap_2().child(privacy).child(h_flex().pl_1().child(privacy_link)).into_any_element(),
            model_row.into_any_element(),
            key.into_any_element(),
            usage.into_any_element(),
        ]
    }

    /// The API key row: paste and save one, or check or remove the saved one.
    fn render_key(&mut self, provider: Provider, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let state = cx.global::<ChatModelSettings>().key(provider).clone();
        let status =
            self.key_status.as_ref().filter(|(for_provider, _)| *for_provider == provider).map(|(_, s)| s.clone());
        let busy = matches!(status, Some(KeyStatus::Busy(_)));
        let name = provider.name();

        let (description, control): (String, AnyElement) = match &state {
            KeyState::Reading => ("Reading the system keychain…".into(), div().into_any_element()),
            KeyState::Saved(key) => (
                format!("Saved in your system keychain, ending in “{}”.", key_end(key)),
                h_flex()
                    .gap_2()
                    .child(
                        button("chat-key-check", "Check")
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, _, cx| this.check_key(provider, cx))),
                    )
                    .child(
                        Button::new("chat-key-remove")
                            .ghost()
                            .small()
                            .label("Remove")
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, _, cx| this.remove_key(provider, cx))),
                    )
                    .into_any_element(),
            ),
            KeyState::Missing | KeyState::Failed(_) => {
                let input = self.key_input(window, cx);
                let empty = input.read(cx).value().trim().is_empty();
                let description = match &state {
                    KeyState::Failed(err) => format!("Couldn't use the system keychain: {err}."),
                    _ => format!("Paste a key from your {name} account. It's kept in your system keychain."),
                };
                (
                    description,
                    h_flex()
                        .gap_2()
                        .child(div().w(px(240.)).child(Input::new(&input).small().mask_toggle().disabled(busy)))
                        .child(
                            button("chat-key-save", "Save")
                                .disabled(busy || empty)
                                .on_click(cx.listener(move |this, _, window, cx| this.save_key(provider, window, cx))),
                        )
                        .into_any_element(),
                )
            }
        };

        let theme = cx.theme();
        let status = status.map(|status| match status {
            KeyStatus::Busy(what) => div().text_color(theme.muted_foreground).child(what),
            KeyStatus::Works => div().text_color(theme.success).child(format!("{name} accepted the key.")),
            KeyStatus::Failed(error) => div().text_color(theme.danger).child(error),
        });
        let get_key =
            matches!(state, KeyState::Missing).then(|| external("chat-get-key", "Get an API key", provider.keys_url()));
        v_flex()
            .gap_2()
            .child(row("API key", description, control, cx))
            .children(status.map(|status| status.text_sm()))
            .children(get_key.map(|link| h_flex().child(link)))
    }

    /// The key field, made once and kept while the pane lives.
    fn key_input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(input) = &self.key_input {
            return input.clone();
        }
        let input = cx.new(|cx| InputState::new(window, cx).masked(true).placeholder("API key"));
        self._key_input_subscription =
            Some(cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    if let Some(provider) = cx.global::<ChatModelSettings>().provider {
                        this.save_key(provider, window, cx);
                    }
                }
                InputEvent::Change => cx.notify(),
                _ => {}
            }));
        self.key_input = Some(input.clone());
        input
    }

    /// Saves the pasted key, then checks it.
    fn save_key(&mut self, provider: Provider, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = &self.key_input else { return };
        let key = input.read(cx).value().trim().to_string();
        if key.is_empty() || matches!(self.key_status, Some((_, KeyStatus::Busy(_)))) {
            return;
        }
        input.update(cx, |input, cx| input.set_value("", window, cx));
        self.key_status = Some((provider, KeyStatus::Busy("Saving…")));
        cx.notify();
        let pane = cx.entity().downgrade();
        chat_model::save_key(
            provider,
            key,
            move |error, cx| {
                let _ = pane.update(cx, |this, cx| match error {
                    Some(error) => {
                        this.key_status =
                            Some((provider, KeyStatus::Failed(format!("Couldn't save the key: {error}."))));
                        cx.notify();
                    }
                    None => this.check_key(provider, cx),
                });
            },
            cx,
        );
    }

    fn remove_key(&mut self, provider: Provider, cx: &mut Context<Self>) {
        self.key_status = Some((provider, KeyStatus::Busy("Removing…")));
        cx.notify();
        let pane = cx.entity().downgrade();
        chat_model::remove_key(
            provider,
            move |error, cx| {
                let _ = pane.update(cx, |this, cx| {
                    this.key_status =
                        error.map(|error| (provider, KeyStatus::Failed(format!("Couldn't remove the key: {error}."))));
                    cx.notify();
                });
            },
            cx,
        );
    }

    /// Asks the provider for a one-word reply with the saved key.
    fn check_key(&mut self, provider: Provider, cx: &mut Context<Self>) {
        let Some(config) = cx.global::<ChatModelSettings>().cloud().filter(|config| config.provider == provider) else {
            return;
        };
        self.key_status = Some((provider, KeyStatus::Busy("Checking…")));
        cx.notify();
        let check = cx.background_spawn(async move { cloud::check(config) });
        cx.spawn(async move |this, cx| {
            let status = match check.await {
                Ok(()) => KeyStatus::Works,
                Err(error) => KeyStatus::Failed(check_failed(&error)),
            };
            let _ = this.update(cx, |this, cx| {
                this.key_status = Some((provider, status));
                cx.notify();
            });
        })
        .detach();
    }
}

/// `Anthropic (Claude)`.
fn provider_label(provider: Provider) -> &'static str {
    match provider {
        Provider::Anthropic => "Anthropic (Claude)",
        Provider::OpenAi => "OpenAI (ChatGPT)",
    }
}

/// The last four characters of a key, to tell keys apart without showing one.
fn key_end(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    chars[chars.len().saturating_sub(4)..].iter().collect()
}

/// What a failed key check means here: a rejected key is the key's fault, the rest isn't.
fn check_failed(error: &ChatError) -> String {
    match error {
        ChatError::BadKey { provider } => format!("{provider} didn't accept the key. Check it, or make a new one."),
        other => other.to_string(),
    }
}

/// A link to a page on the provider's site.
fn external(id: &'static str, label: &'static str, url: &'static str) -> Button {
    Button::new(id).link().small().label(label).on_click(move |_, _, cx| cx.open_url(url))
}

/// Settings › Chat model's "Use the GPU", saved as `on` or `off`.
const GPU_KEY: &str = "chat_gpu";

/// Reads the saved GPU setting from the `Store`. Call after setting the store, and after a restore.
pub fn load_chat_gpu(cx: &App) {
    let saved = cx.global::<Store>().setting(GPU_KEY).ok().flatten();
    llama::set_use_gpu(saved.as_deref() != Some("off"));
}

/// Where the chat model runs, under "Use the GPU": `gpu` is `None` while llama.cpp
/// looks for one, `on` the switch, and `placement` where the model last loaded.
fn gpu_description(gpu: Option<&Option<Gpu>>, on: bool, placement: Option<Placement>) -> String {
    let gpu = match gpu {
        None => return "Looking for a GPU…".into(),
        Some(None) => return "No GPU the model can use was found, so it runs on the processor.".into(),
        Some(Some(gpu)) => gpu,
    };
    let name = format!("{} ({})", gpu.name, gpu.api);
    let next = "An open chat keeps running where it started.";
    match placement {
        _ if !on => format!("Off: the model runs on the processor. {next}"),
        Some(Placement::Gpu(used)) if used == *gpu => format!("Runs on {name}."),
        Some(Placement::Cpu { gpu_failed: Some(_) }) => {
            format!("{name} couldn’t run the model, so it ran on the processor. It’s tried again with the next chat.")
        }
        Some(_) => format!("On: the model runs on {name}. {next}"),
        None => format!("The model runs on {name}."),
    }
}

/// The muted line that opens a tab.
fn intro(text: &'static str, cx: &App) -> Div {
    div().text_sm().text_color(cx.theme().muted_foreground).child(text)
}

/// One setting: its name and an explanation on the left, its control on the right.
fn row(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    h_flex()
        .gap_6()
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(div().font_weight(FontWeight::MEDIUM).child(title.into()))
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(description.into())),
        )
        .child(div().flex_none().child(control))
}

/// An outline button for a setting's command.
fn button(id: &'static str, label: &'static str) -> Button {
    Button::new(id).outline().small().label(label)
}

/// A button showing `value`'s label, with a menu of `options` (value, label).
fn dropdown(
    id: ElementId,
    options: Vec<(&'static str, &'static str)>,
    value: &'static str,
    disabled: bool,
    on_change: impl Fn(&str, &mut App) + 'static,
) -> impl IntoElement {
    let label = options.iter().find(|(option, _)| *option == value).map_or(value, |(_, label)| *label);
    let on_change = Rc::new(on_change);
    Button::new(id).outline().small().label(label).dropdown_caret(true).disabled(disabled).dropdown_menu_with_anchor(
        Anchor::TopRight,
        move |menu, _, _| {
            options.iter().fold(menu, |menu, (option, label)| {
                let (option, on_change) = (*option, on_change.clone());
                menu.item(
                    PopupMenuItem::new(*label).checked(option == value).on_click(move |_, _, cx| on_change(option, cx)),
                )
            })
        },
    )
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

impl Render for SettingsPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.page {
            VOICE => self.render_voice(cx),
            CHAT_MODEL => self.render_chat_model(window, cx),
            _ => self.render_data(cx),
        };
        let tabs = TabBar::new("settings-tabs")
            .underline()
            .selected_index(self.page)
            .children(PAGES.map(|label| TabItem::new().label(label)))
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                this.page = *ix;
                cx.notify();
            }));

        v_flex()
            .size_full()
            .child(kit::column(
                COLUMN_WIDTH,
                v_flex()
                    .px_8()
                    .pt_8()
                    .gap_4()
                    .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child("Settings"))
                    .child(tabs),
            ))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .id(SharedString::from(format!("settings-{}", PAGES[self.page].to_lowercase())))
                    .child(kit::column(COLUMN_WIDTH, div().px_8().py_6().child(body))),
            )
    }
}
