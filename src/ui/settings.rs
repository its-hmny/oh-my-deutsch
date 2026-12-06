//! Settings section (⌘,): the Data page (what's stored, backing up and
//! restoring) and the Voice page (voice, pace, hidden text, speech models).
//! See `docs/design/backup.md`.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    setting::{SelectIndex, SettingField, SettingGroup, SettingItem, SettingPage, Settings},
};
use gpui_kit::*;

use crate::stats;
use crate::store::Store;
use crate::store::backup::{self, BackupInfo};
use crate::ui::backup::{self as backup_ui, OnRestored, REVEAL};
use crate::ui::voice::{self, VoiceSettings, VoiceSetup, installed_voices};
use crate::voice::models::VOICES;
use crate::voice::tts::Pace;

/// Asks the root view to rebuild the panes, after a restore from this pane.
pub struct Restored;

pub struct SettingsPane {
    voice_setup: Entity<VoiceSetup>,
    /// The page shown first: 0 is Data, 1 is Voice.
    page: usize,
    /// What the Data page shows, for the store revision it was read at.
    data: Option<(u64, Rc<Data>)>,
    _setup_subscription: Subscription,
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
    /// `voice_setup` is the speech models' download state, shared with the Voice pane.
    pub fn new(voice_setup: Entity<VoiceSetup>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&voice_setup, |_, _, _, cx| cx.notify());
        Self { voice_setup, page: 0, data: None, _setup_subscription: subscription }
    }

    /// Opens the Voice page instead of Data, for `examples/screenshots.rs`.
    #[cfg(feature = "screenshots")]
    pub fn show_voice(&mut self, cx: &mut Context<Self>) {
        self.page = 1;
        cx.notify();
    }

    fn data(&mut self, cx: &App) -> Rc<Data> {
        let store = cx.global::<Store>();
        if self.data.as_ref().is_none_or(|(revision, _)| *revision != store.revision()) {
            self.data = Some((store.revision(), Rc::new(Data::read(store, &backup_ui::backups_dir(cx)))));
        }
        self.data.as_ref().expect("filled above").1.clone()
    }

    fn data_page(&mut self, cx: &mut Context<Self>) -> SettingPage {
        let data = self.data(cx);
        let pane = cx.entity().downgrade();
        let on_restored: OnRestored = Rc::new(move |_, cx| {
            let _ = pane.update(cx, |_, cx| cx.emit(Restored));
        });

        let location = crate::store::data_dir();
        let progress = SettingItem::new(
            "Your progress",
            button("show-progress-file", REVEAL, move |_, cx| cx.reveal_path(&location.join("progress.db"))),
        )
        .description(format!("{}, kept in {}.", data.contents, voice::tilde(&crate::store::data_dir())));

        let backed_up = match &data.last_backup {
            Some(last) => format!("Last backup: {last}."),
            None => "No backups yet. Save a copy somewhere safe, like iCloud Drive or a USB stick.".to_string(),
        };
        let back_up = SettingItem::new("Back up", button("back-up-now", "Back Up Now…", backup_ui::back_up))
            .description(backed_up);

        let restore = SettingItem::new(
            "Restore",
            button("restore-from-backup", "Restore from Backup…", {
                let on_restored = on_restored.clone();
                move |window, cx| backup_ui::restore(on_restored.clone(), window, cx)
            }),
        )
        .description("Replace your progress with a backup. Your current progress is saved first.");

        let copies = data.copies.iter().enumerate().map(|(ix, copy)| {
            let data = data.clone();
            let on_restored = on_restored.clone();
            SettingItem::new(
                format!("Before the restore on {}", copy.made),
                SettingField::element(move |_: &_, _: &mut Window, _: &mut App| {
                    let (data, on_restored) = (data.clone(), on_restored.clone());
                    Button::new(("restore-safety-copy", ix)).ghost().small().label("Restore…").on_click(
                        move |_, window, cx| {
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
                        },
                    )
                }),
            )
            .description(format!("{}.", capitalized(&backup_ui::counts(&copy.info))))
        });

        SettingPage::new("Data")
            .description("Your progress lives in one file on this computer. Back it up to keep it safe or move it.")
            .group(SettingGroup::new().items([progress, back_up, restore]).items(copies))
    }

    fn voice_page(&self, cx: &App) -> SettingPage {
        let installed = installed_voices(cx);
        let no_voice = installed.is_empty();
        // With nothing installed the field is disabled, but still names the voice that will play.
        let voices: Vec<(SharedString, SharedString)> = if no_voice { VOICES.iter().collect() } else { installed }
            .iter()
            .map(|voice| (voice.id.into(), voice.title.into()))
            .collect();
        let voice_item = SettingItem::new(
            "Voice",
            SettingField::dropdown(
                voices,
                |cx| {
                    // The voice that plays: the chosen one, or the first installed if it's gone.
                    let chosen = cx.global::<VoiceSettings>().voice;
                    let installed = installed_voices(cx);
                    let playing = installed.iter().find(|voice| voice.id == chosen).or(installed.first());
                    playing.map_or(chosen, |voice| voice.id).into()
                },
                |id, cx| {
                    if let Some(voice) = installed_voices(cx).into_iter().find(|voice| voice.id == id.as_ref()) {
                        voice::update_settings(cx, |settings| settings.voice = voice.id);
                    }
                },
            ),
        )
        .description(if no_voice {
            "Download a voice under Speech models first."
        } else {
            "Who the Partner speaks with. A chat that's open keeps its voice; switch it there."
        })
        .disabled(no_voice);

        // 0.7× is left to a chat's "Slower", which plays one turn two steps down.
        let paces = Pace::ALL[1..].iter().map(|pace| (pace.label.into(), pace.label.into())).collect();
        let pace = SettingItem::new(
            "Pace",
            SettingField::dropdown(
                paces,
                |cx| cx.global::<VoiceSettings>().pace.label.into(),
                |label, cx| {
                    if let Some(pace) = Pace::ALL.iter().find(|pace| pace.label == label.as_ref()) {
                        voice::update_settings(cx, |settings| settings.pace = *pace);
                    }
                },
            ),
        )
        .description("How fast the Partner speaks.");

        let hide_text = SettingItem::new(
            "Hide text",
            SettingField::switch(
                |cx| cx.global::<VoiceSettings>().hide_text,
                |hide, cx| voice::update_settings(cx, |settings| settings.hide_text = hide),
            ),
        )
        .description("Listening practice: show the Partner's words only after they're spoken.");

        let setup = self.voice_setup.clone();
        let models = SettingItem::render(move |_, _, _| setup.clone());

        SettingPage::new("Voice")
            .description("How the Partner sounds in a voice chat, and the speech models on this computer.")
            .group(SettingGroup::new().items([voice_item, pace, hide_text, models]))
    }
}

/// An outline button for a setting's field.
fn button(
    id: &'static str,
    label: &'static str,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> SettingField<SharedString> {
    let on_click = Rc::new(on_click);
    SettingField::element(move |_: &_, _: &mut Window, _: &mut App| {
        let on_click = on_click.clone();
        Button::new(id).outline().small().label(label).on_click(move |_, window, cx| on_click(window, cx))
    })
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

impl Render for SettingsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pages = [self.data_page(cx), self.voice_page(cx)];
        div().size_full().bg(cx.theme().background).child(
            Settings::new("settings")
                .sidebar_width(px(200.))
                .default_selected_index(SelectIndex { page_ix: self.page, group_ix: None })
                .pages(pages),
        )
    }
}
