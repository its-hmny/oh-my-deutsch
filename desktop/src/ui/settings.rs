//! Settings section (⌘,): the Data page (what's stored, backing up and
//! restoring), the Voice page (voice, pace, hidden text, speech models) and the
//! Providers page (the CLI Conversation and Voice run on). See
//! `docs/design/backup.md` and `docs/design/chat.md`.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    menu::{DropdownMenu as _, PopupMenuItem},
    scroll::ScrollableElement as _,
    switch::Switch,
    tab::{Tab as TabItem, TabBar},
    v_flex,
};
use gpui_kit::*;

use crate::chat::provider::{self, Health, Provider};
use crate::stats;
use crate::store::Store;
use crate::store::backup::{self, BackupInfo};
use crate::ui::backup::{self as backup_ui, OnRestored, REVEAL};
use crate::ui::kit;
use crate::ui::providers::{self, ProviderStatus};
use crate::ui::voice::{self, VoiceSettings, VoiceSetup, installed_voices};
use crate::voice::models::VOICES;
use crate::voice::tts::Pace;

/// Asks the root view to rebuild the panes, after a restore from this pane.
pub struct Restored;

/// Width of the header and the page below it, centred in the pane.
const COLUMN_WIDTH: Pixels = px(760.);
const PAGES: [&str; 3] = ["Data", "Voice", "Providers"];
const VOICE: usize = 1;
const PROVIDERS: usize = 2;

pub struct SettingsPane {
    voice_setup: Entity<VoiceSetup>,
    providers: Entity<ProviderStatus>,
    /// The open tab, an index into [`PAGES`].
    page: usize,
    /// What the Data page shows, for the store revision it was read at.
    data: Option<(u64, Rc<Data>)>,
    _subscriptions: [Subscription; 2],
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
    /// `providers` whether the chat providers work, shared with Conversation and Voice.
    pub fn new(voice_setup: Entity<VoiceSetup>, providers: Entity<ProviderStatus>, cx: &mut Context<Self>) -> Self {
        let subscriptions = [
            cx.subscribe(&voice_setup, |_, _, _, cx| cx.notify()),
            cx.subscribe(&providers, |_, _, _, cx| cx.notify()),
        ];
        Self { voice_setup, providers, page: 0, data: None, _subscriptions: subscriptions }
    }

    /// Opens the Voice tab, for `helpers/screenshots`.
    #[cfg(feature = "screenshots")]
    pub fn show_voice(&mut self, cx: &mut Context<Self>) {
        self.page = VOICE;
        cx.notify();
    }

    /// Opens the Providers tab.
    pub fn show_providers(&mut self, cx: &mut Context<Self>) {
        self.page = PROVIDERS;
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
    fn render_providers(&self, cx: &mut Context<Self>) -> Div {
        let sections: Vec<Div> = provider::all()
            .iter()
            .map(|&provider| self.render_provider(provider, self.providers.read(cx).health(provider).cloned(), cx))
            .collect();
        v_flex()
            .gap_6()
            .child(intro("Conversation and Voice run on an AI coding agent installed on this computer.", cx))
            .children(sections)
    }

    fn render_provider(&self, provider: &'static dyn Provider, health: Option<Health>, cx: &App) -> Div {
        let settings = providers::settings(provider, cx).clone();
        let id = |name: &str| SharedString::from(format!("{}-{name}", provider.id()));
        let version = |version: &Option<String>| version.as_ref().map(|v| format!("Version {v}, ")).unwrap_or_default();
        let status_text = match &health {
            None => "Checking…".to_string(),
            Some(Health::Ready { version: v, .. }) => capitalized(&format!("{}signed in.", version(v))),
            Some(Health::SignedOut { version: v, .. }) => {
                capitalized(&format!("{}not signed in. {}", version(v), provider.sign_in_hint()))
            }
            Some(Health::NotInstalled) => format!("Not installed. {}", provider.install_hint()),
            Some(Health::Broken { reason, .. }) => format!("Didn't start ({reason})."),
        };
        let providers = self.providers.clone();
        let status = row(
            "Status",
            status_text,
            Button::new(id("check-again"))
                .outline()
                .small()
                .label("Check again")
                .loading(health.is_none())
                .disabled(health.is_none())
                .on_click(move |_, _, cx| providers.update(cx, |providers, cx| providers.check(cx))),
            cx,
        );

        let found = match &health {
            Some(Health::Ready { binary, .. } | Health::SignedOut { binary, .. } | Health::Broken { binary, .. }) => {
                Some(binary.clone())
            }
            _ => None,
        };
        let location_text = match (&settings.binary, found) {
            (Some(chosen), _) => format!("{}, chosen by hand.", kit::short_path(chosen)),
            (None, Some(found)) => format!("{}, found automatically.", kit::short_path(&found)),
            (None, None) => "Not found. Choose the program if it's installed somewhere unusual.".to_string(),
        };
        let providers = self.providers.clone();
        let choose = Button::new(id("choose-binary")).outline().small().label("Choose…").on_click(move |_, _, cx| {
            let chosen = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some("Choose".into()),
            });
            let providers = providers.clone();
            cx.spawn(async move |cx| {
                let Ok(Ok(Some(paths))) = chosen.await else { return };
                let Some(path) = paths.into_iter().next() else { return };
                cx.update(|cx| {
                    providers::update_settings(provider, cx, |settings| settings.binary = Some(path));
                    providers.update(cx, |providers, cx| providers.check(cx));
                });
            })
            .detach();
        });
        let providers = self.providers.clone();
        let detected = settings.binary.is_some().then(|| {
            Button::new(id("use-detected")).ghost().small().label("Use detected").on_click(move |_, _, cx| {
                providers::update_settings(provider, cx, |settings| settings.binary = None);
                providers.update(cx, |providers, cx| providers.check(cx));
            })
        });
        let location = row("Location", location_text, h_flex().gap_2().children(detected).child(choose), cx);

        let choices = |choices: &'static [provider::Choice]| choices.iter().map(|c| (c.id, c.label)).collect();
        let model = row(
            "Model",
            "Used by both the Partner and the Tutor. A chat that's open keeps its model.",
            dropdown(id("model").into(), choices(provider.models()), settings.model, false, move |chosen, cx| {
                if let Some(choice) = provider.models().iter().find(|choice| choice.id == chosen) {
                    providers::update_settings(provider, cx, |settings| settings.model = choice.id);
                }
            }),
            cx,
        );
        let effort = row(
            "Effort",
            "How long it thinks before replying. Low keeps replies quick.",
            dropdown(id("effort").into(), choices(provider.efforts()), settings.effort, false, move |chosen, cx| {
                if let Some(choice) = provider.efforts().iter().find(|choice| choice.id == chosen) {
                    providers::update_settings(provider, cx, |settings| settings.effort = choice.id);
                }
            }),
            cx,
        );

        v_flex()
            .gap_6()
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(provider.name()))
            .child(status)
            .child(location)
            .child(model)
            .child(effort)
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.page {
            VOICE => self.render_voice(cx),
            PROVIDERS => self.render_providers(cx),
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
